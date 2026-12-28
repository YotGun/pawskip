//! KDE Plasma on Wayland. A script inside KWin tells where the pointer is.
//! What it looks like is only on the screen, see `shape`.
use super::{
    arrow::{Arrow, Way},
    files,
    shape::{Shape, Shot, REACH},
    trace,
    wayland::{Eyes, Look, State},
    x11::writes,
    Input,
};
use crate::model::Pt;
use rustix::{
    event::{eventfd, EventfdFlags},
    fd::{AsFd, BorrowedFd, OwnedFd},
    pipe::{pipe_with, PipeFlags},
};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::Read,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use zbus::{
    blocking::{Connection, MessageIterator, Proxy},
    zvariant::{Fd, OwnedValue, Value},
};

const SCRIPT: &str = include_str!("../../native/kwin.js");
const PLUGIN: &str = "pawskip";
/// Control, Alt and P in the numbers of Qt.
const KEYS: i32 = 0x0c00_0050;
const ACTION: [&str; 4] = ["pawskip", "pause", "Pawskip", "Pause or resume the pet"];

#[derive(Default)]
struct Seen {
    /// The numbers of the script, and the class of the front window.
    at: Option<([f32; 8], String)>,
    moved: bool,
    pressed: bool,
}
type Shared = Arc<Mutex<Seen>>;

pub struct Kde {
    bus: Connection,
    seen: Shared,
    bell: Arc<OwnedFd>,
    arrow: Arrow,
    shape: Shape,
    front: (bool, bool),
    since: Instant,
}

fn scripting(bus: &Connection) -> zbus::Result<Proxy<'static>> {
    let face = "org.kde.kwin.Scripting";
    Proxy::new(bus, "org.kde.KWin", "/Scripting", face)
}
/// Takes the script out of KWin again.
pub fn unload() {
    if let Ok(bus) = Connection::session() {
        let done = scripting(&bus).and_then(|s| s.call::<_, _, bool>("unloadScript", &PLUGIN));
        let _ = done;
    }
}
fn load(bus: &Connection) -> zbus::Result<()> {
    let name = bus.unique_name().map(|n| n.to_string());
    let file = files::runtime().map(|f| f.join("pawskip-kwin.js"));
    let (Some(name), Some(file)) = (name, file) else {
        return Err(zbus::Error::InvalidReply);
    };
    fs::write(&file, SCRIPT.replace("@NAME@", &name))?;
    let service = scripting(bus)?;
    // One of an earlier run may still be there.
    let _: Result<bool, _> = service.call("unloadScript", &PLUGIN);
    let path = file.to_string_lossy().to_string();
    let id: i32 = service.call("loadScript", &(path, PLUGIN))?;
    // The place changed with Plasma 6.
    let run = |path: String| {
        let face = "org.kde.kwin.Script";
        Proxy::new(bus, "org.kde.KWin", path, face)?.call::<_, _, ()>("run", &())
    };
    run(format!("/Scripting/Script{id}")).or_else(|_| run(format!("/{id}")))
}
fn numbers(text: &str) -> Option<([f32; 8], String)> {
    let mut words = text.split(' ');
    let mut all = [0.; 8];
    for value in &mut all {
        *value = words.next()?.parse().ok()?;
    }
    Some((all, words.next().unwrap_or_default().into()))
}

impl Kde {
    pub fn new() -> Option<Self> {
        let bus = Connection::session().ok()?;
        let seen = Shared::default();
        let bell = Arc::new(eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK).ok()?);
        let (own, all, ring) = (bus.clone(), seen.clone(), bell.clone());
        let messages = MessageIterator::from(&bus);
        std::thread::spawn(move || {
            for message in messages.flatten() {
                let head = message.header();
                let member = head.member().map(|m| m.to_string()).unwrap_or_default();
                let face = head.interface().map(|m| m.to_string()).unwrap_or_default();
                if face == files::NAME && member == "at" {
                    let _ = own.reply(&head, &());
                    let text: String = message.body().deserialize().unwrap_or_default();
                    let mut seen = all.lock().unwrap();
                    seen.at = numbers(&text).or(seen.at.take());
                    seen.moved = true;
                } else if member == "globalShortcutPressed" {
                    let text: Result<(String, String, i64), _> = message.body().deserialize();
                    if text.is_ok_and(|t| t.0 == ACTION[0] && t.1 == ACTION[1]) {
                        all.lock().unwrap().pressed = true;
                    }
                } else {
                    continue;
                }
                let _ = rustix::io::write(&*ring, &1u64.to_ne_bytes());
            }
        });
        if let Err(e) = load(&bus) {
            trace(|| format!("no script in KWin: {e}"));
        }
        Some(Self {
            shape: Shape::new(Some(Way::Kde), {
                let bus = bus.clone();
                Box::new(move |at, scale, pointer| {
                    shoot(&bus, at, scale, pointer).map_err(|e| e.to_string())
                })
            }),
            bus,
            seen,
            bell,
            arrow: Arrow::new(Some(Way::Kde)),
            front: (false, false),
            since: Instant::now(),
        })
    }
    fn keys(&self, on: bool) -> zbus::Result<bool> {
        let (service, face) = ("org.kde.kglobalaccel", "org.kde.KGlobalAccel");
        let all = Proxy::new(&self.bus, service, "/kglobalaccel", face)?;
        let action = ACTION.to_vec();
        if !on {
            let _: bool = all.call("unregister", &(ACTION[0], ACTION[1]))?;
            return Ok(true);
        }
        all.call::<_, _, ()>("doRegister", &(&action,))?;
        // Present now, and without the keys of an earlier run.
        let got: Vec<i32> = all.call("setShortcut", &(&action, vec![KEYS], 6u32))?;
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface("org.kde.kglobalaccel.Component")?
            .member("globalShortcutPressed")?
            .build();
        zbus::blocking::fdo::DBusProxy::new(&self.bus)?.add_match_rule(rule)?;
        Ok(got.contains(&KEYS))
    }
}
impl Drop for Kde {
    fn drop(&mut self) {
        let _ = self.keys(false);
        unload();
    }
}
impl Eyes for Kde {
    fn fds(&self) -> Vec<BorrowedFd<'_>> {
        vec![self.bell.as_fd()]
    }
    fn pump(&mut self, all: &mut Vec<Input>) {
        let _ = rustix::io::read(&*self.bell, &mut [0u8; 8]);
        let mut seen = self.seen.lock().unwrap();
        if std::mem::take(&mut seen.moved) {
            all.push(Input::Moved);
        }
        if std::mem::take(&mut seen.pressed) {
            all.push(Input::Shortcut);
        }
    }
    fn look(&mut self, state: &mut State) -> Option<Look> {
        let (at, class) = self.seen.lock().unwrap().at.clone()?;
        let [x, y, left, top, wide, high, end, covers] = at;
        self.front = (covers > 0., writes(&class));
        let on = state.screens.iter().find(|s| s.holds(x, y));
        let scale = on.or(state.screens.first()).map_or(1., |s| s.scale());
        let (kind, _) = self.shape.look((x, y), scale, self.arrow.hiding());
        Some(Look {
            at: Pt(x, y),
            screen: [left, top, wide, high],
            ledge: if end < top + high { end } else { 0. },
            unit: 1.,
            scale,
            kind,
            buttons: 0,
            held: false,
            keyed: false,
            walks: (false, false),
            nudged: 0.,
            over: false,
        })
    }
    fn front(&mut self) -> (bool, bool) {
        self.front
    }
    fn hide_arrow(&mut self) -> bool {
        if self.shape.works() {
            self.arrow.hide(self.shape.last().1);
        }
        self.shape.last().1
    }
    fn show_arrow(&mut self) {}
    fn rest(&mut self) {
        self.arrow.rest(self.shape.last().1);
    }
    fn theme(&self) -> Option<String> {
        Some(Way::Kde.real().0)
    }
    fn shortcut(&mut self, on: bool) -> bool {
        self.keys(on).unwrap_or(false)
    }
    fn note(&mut self) -> Option<crate::ui::Note> {
        let late = self.since.elapsed() > Duration::from_secs(5);
        let blind = late && self.seen.lock().unwrap().at.is_none();
        blind.then_some(crate::ui::Note::Blind)
    }
}

/// A picture of the place under the pointer, or of the same without it.
fn shoot(bus: &Connection, at: (f32, f32), scale: f32, pointer: bool) -> zbus::Result<Shot> {
    let (left, top) = ((at.0 - REACH).floor() as i32, (at.1 - REACH).floor() as i32);
    let side = (REACH * 2.) as u32;
    let (from, to) = pipe_with(PipeFlags::CLOEXEC).map_err(std::io::Error::from)?;
    let mut wishes = HashMap::<&str, Value>::new();
    wishes.insert("include-cursor", pointer.into());
    wishes.insert("native-resolution", true.into());
    // The pet and the toy move, which would look like another pointer.
    wishes.insert("hide-caller-windows", true.into());
    let service = Proxy::new(
        bus,
        "org.kde.KWin.ScreenShot2",
        "/org/kde/KWin/ScreenShot2",
        "org.kde.KWin.ScreenShot2",
    )?;
    let body = (left, top, side, side, wishes, Fd::from(to));
    let about: HashMap<String, OwnedValue> = service.call("CaptureArea", &body)?;
    drop(body);
    let number = |key: &str| {
        let value = about.get(key).and_then(|v| u32::try_from(v).ok());
        value.ok_or(zbus::Error::InvalidReply)
    };
    let (wide, high, stride) = (number("width")?, number("height")?, number("stride")?);
    if wide > 2048 || high > 2048 || stride < wide * 4 || stride > 1 << 16 {
        return Err(zbus::Error::InvalidReply);
    }
    let mut data = vec![];
    File::from(from)
        .take(stride as u64 * high as u64)
        .read_to_end(&mut data)?;
    // From 16 on, the formats of Qt with 32 bits begin with red.
    let red_first = number("format")? >= 16;
    let mut pixels = vec![];
    for row in data.chunks_exact(stride as usize) {
        for p in row[..wide as usize * 4].as_chunks::<4>().0 {
            pixels.push(if red_first {
                [p[0], p[1], p[2]]
            } else {
                [p[2], p[1], p[0]]
            });
        }
    }
    Ok(Shot {
        wide: wide as usize,
        pixels,
        at: ((at.0 - left as f32) * scale, (at.1 - top as f32) * scale),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_script_is_understood() {
        let (all, class) = numbers("12.5 40 0 0 1920 1080 1040 0 org.kde.dolphin").unwrap();
        assert_eq!((all[0], all[6], &*class), (12.5, 1040., "org.kde.dolphin"));
        assert!(numbers("1 2 3").is_none());
        assert_eq!(numbers("1 2 0 0 5 5 5 1 ").unwrap().1, "");
    }
}
