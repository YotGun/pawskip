//! GNOME on Wayland. A small extension shows the pictures and tells what the
//! pointer does, because GNOME lets nobody else do either. It is written to
//! the folder of the user, and GNOME loads it with the next login.
use super::{
    cursors::{Kind, Picture, Themes},
    files,
    wayland::{Eyes, Input, Look, Stage, State},
    x11::writes,
};
use crate::{app::Frame, model::Pt, ui::Note};
use rustix::{
    fd::{AsFd, BorrowedFd},
    mm::{mmap, munmap, MapFlags, ProtFlags},
};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, ErrorKind, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};

const ID: &str = "pawskip@yotgun.github.io";
const SOURCE: &str = include_str!("../../native/gnome.js");
/// GNOME 45 changed how extensions begin and end.
const NEW: [&str; 2] = [
    "import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';
import * as Config from 'resource:///org/gnome/shell/misc/config.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';",
    "export default class {
    enable() {
        this.pawskip = new Pawskip();
    }

    disable() {
        this.pawskip.destroy();
        this.pawskip = null;
    }
}",
];
const OLD: [&str; 2] = [
    "const {Clutter, Cogl, Gio, GLib, Meta, Shell, St} = imports.gi;
const Config = imports.misc.config;
const Main = imports.ui.main;",
    "class Extension {
    enable() {
        this.pawskip = new Pawskip();
    }

    disable() {
        this.pawskip.destroy();
        this.pawskip = null;
    }
}

function init() {
    return new Extension();
}",
];

fn run(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    let ok = out.status.success();
    ok.then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
/// The main number of the installed GNOME.
fn version() -> Option<u32> {
    let text = run("gnome-shell", &["--version"])?;
    let number = text
        .split_whitespace()
        .find(|w| w.starts_with(|c: char| c.is_ascii_digit()))?;
    number.split('.').next()?.parse().ok()
}
fn folder() -> Option<PathBuf> {
    let data = files::data()?;
    Some(data.join("gnome-shell/extensions").join(ID))
}
fn script(version: u32) -> String {
    let [first, last] = if version >= 45 { NEW } else { OLD };
    SOURCE
        .replace("//@IMPORTS@", first)
        .replace("//@EXTENSION@", last)
}
fn about(version: u32) -> String {
    let all: Vec<String> = if version >= 45 { 45..80 } else { 40..45 }
        .map(|v| format!("\"{v}\""))
        .collect();
    format!(
        "{{\"uuid\":\"{ID}\",\"name\":\"Pawskip\",\"description\":\"Shows the pet of \
         Pawskip above everything and tells it about the pointer.\",\
         \"url\":\"https://github.com/YotGun/pawskip\",\"shell-version\":[{}]}}\n",
        all.join(",")
    )
}
/// The list of extensions with this one in it or not. Nothing if it is right.
fn listed(list: &str, on: bool) -> Option<String> {
    let own = format!("'{ID}'");
    let inner = list.trim().trim_start_matches("@as").trim();
    let inner = inner.trim_start_matches('[').trim_end_matches(']');
    let mut all: Vec<&str> = inner.split(',').map(str::trim).collect();
    all.retain(|v| !v.is_empty());
    if all.contains(&own.as_str()) == on {
        return None;
    }
    if on {
        all.push(&own);
    } else {
        all.retain(|v| *v != own);
    }
    Some(format!("[{}]", all.join(", ")))
}
fn list(on: bool) {
    const PLACE: [&str; 2] = ["org.gnome.shell", "enabled-extensions"];
    let Some(old) = run("gsettings", &["get", PLACE[0], PLACE[1]]) else {
        return;
    };
    if let Some(new) = listed(&old, on) {
        run("gsettings", &["set", PLACE[0], PLACE[1], &new]);
    }
}
/// Writes the extension and switches it on for the next login.
fn install() -> bool {
    let (Some(folder), Some(version)) = (folder(), version()) else {
        return false;
    };
    let mut new = false;
    let _ = fs::create_dir_all(&folder);
    for (name, text) in [
        ("extension.js", script(version)),
        ("metadata.json", about(version)),
    ] {
        let file = folder.join(name);
        if fs::read_to_string(&file).ok().as_deref() != Some(&text) {
            new |= fs::write(file, text).is_ok();
        }
    }
    list(true);
    new
}
pub fn remove() {
    if let Some(folder) = folder().filter(|f| f.exists()) {
        list(false);
        let _ = fs::remove_dir_all(folder);
    }
}

/// A file in memory that both sides see.
struct Pages {
    at: *mut u8,
    size: usize,
    next: usize,
}
impl Pages {
    /// Three pictures fit, so that one is always finished.
    fn new(size: usize) -> Option<Self> {
        let path = files::runtime()?.join("pawskip-pages");
        let _ = fs::remove_file(&path);
        let file = File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path)
            .ok()?;
        file.set_len(size as u64).ok()?;
        let at = unsafe {
            mmap(
                std::ptr::null_mut(),
                size,
                ProtFlags::READ | ProtFlags::WRITE,
                MapFlags::SHARED,
                &file,
                0,
            )
        };
        Some(Self {
            at: at.ok()? as *mut u8,
            size,
            next: 0,
        })
    }
    fn put(&mut self, data: &[u8]) -> usize {
        if self.next + data.len() > self.size {
            self.next = 0;
        }
        let at = self.next;
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), self.at.add(at), data.len()) };
        // Pictures begin at whole pages.
        self.next = (at + data.len()).next_multiple_of(4096);
        at
    }
}
impl Drop for Pages {
    fn drop(&mut self) {
        let _ = unsafe { munmap(self.at as _, self.size) };
    }
}

struct Talk {
    input: BufReader<UnixStream>,
    output: UnixStream,
}
pub struct Gnome {
    door: UnixListener,
    talk: Option<Talk>,
    pages: Option<Pages>,
    themes: Themes,
    /// The number of a shape and what it is.
    shapes: Vec<(u32, Kind, Vec<u8>, (u32, u32))>,
    last: Option<(Look, u32)>,
    fresh: bool,
    front: (bool, bool),
    keyed: Option<Instant>,
    buttons: u8,
    turned: bool,
    /// The mouse tells the direction as well, so nobody has to guess.
    exact: bool,
    /// The extension was written just now, or was here before.
    new: bool,
    seen: bool,
    since: Instant,
    hidden: bool,
    keys: Option<bool>,
    want: bool,
}
impl Gnome {
    pub fn new() -> Option<Self> {
        let path = files::runtime()?.join("pawskip-shell.sock");
        let _ = fs::remove_file(&path);
        let door = UnixListener::bind(path).ok()?;
        door.set_nonblocking(true).ok()?;
        Some(Self {
            door,
            talk: None,
            pages: None,
            themes: Themes::default(),
            shapes: vec![],
            last: None,
            fresh: false,
            front: (false, false),
            keyed: None,
            buttons: 0,
            turned: false,
            exact: false,
            new: install(),
            seen: false,
            since: Instant::now(),
            hidden: false,
            keys: None,
            want: false,
        })
    }
    fn say(&mut self, text: &str) {
        let ok = self
            .talk
            .as_mut()
            .is_some_and(|t| t.output.write_all(format!("{text}\n").as_bytes()).is_ok());
        if !ok {
            self.gone();
        }
    }
    fn gone(&mut self) {
        self.talk = None;
        self.last = None;
        self.shapes.clear();
        self.hidden = false;
        self.pages = None;
    }
    fn kind(&mut self, shape: u32) -> Option<Kind> {
        let at = self.shapes.iter().position(|s| s.0 == shape)?;
        let (_, kind, png, hot) = &self.shapes[at];
        if *kind != Kind::Other {
            return Some(*kind);
        }
        // The themes may have been read by now.
        let page = tiny_skia::Pixmap::decode_png(png).ok()?;
        let pixels: Vec<u32> = page
            .pixels()
            .iter()
            .map(|p| u32::from_be_bytes([p.alpha(), p.red(), p.green(), p.blue()]))
            .collect();
        let found = self.themes.find(&Picture {
            width: page.width(),
            height: page.height(),
            hot: *hot,
            pixels: &pixels,
        })?;
        self.shapes[at].1 = found;
        Some(found)
    }
    fn hear(&mut self, line: &str, all: &mut Vec<Input>) {
        let mut words = line.split(' ');
        match words.next() {
            Some("hello") => {
                self.keys = None;
                if self.want {
                    self.say("keys 1");
                }
                self.say("look");
                all.push(Input::Fresh);
            }
            Some("beat") => all.push(Input::Beat),
            Some("moved") => all.push(Input::Moved),
            Some("key") => all.push(Input::Shortcut),
            Some("keys") => self.keys = Some(words.next() == Some("1")),
            Some("shape") => {
                let mut next = || words.next().and_then(|w| w.parse::<f32>().ok());
                let (Some(id), Some(x), Some(y)) = (next(), next(), next()) else {
                    return;
                };
                let png = words.next().and_then(decode).unwrap_or_default();
                let kind = if png.is_empty() {
                    Kind::Hidden
                } else {
                    Kind::Other
                };
                self.shapes
                    .insert(0, (id as u32, kind, png, (x as u32, y as u32)));
                self.shapes.truncate(4);
            }
            Some("s") => {
                let n: Vec<f32> = words
                    .clone()
                    .take(14)
                    .filter_map(|w| w.parse().ok())
                    .collect();
                let [x, y, mods, typed, turned, l, t, w, h, ledge, unit, density, covers, shape] =
                    n[..]
                else {
                    return;
                };
                let class = words.nth(14).unwrap_or_default();
                let mods = mods as u32;
                let bit = |n: u32| mods >> n & 1 != 0;
                let mut buttons = 0;
                // GNOME swaps the right and the middle button in these.
                for (own, theirs) in [(1, 8), (2, 9), (4, 10)] {
                    buttons |= if bit(theirs) { own } else { 0 };
                }
                self.buttons |= buttons;
                // Control, Alt and Super belong to shortcuts.
                let special = bit(2) || bit(3) || bit(6) || bit(26);
                if typed > 0. && !special {
                    self.keyed = Some(Instant::now());
                }
                if turned > 0. && !self.exact {
                    // GNOME does not say which way, so it is down, which most
                    // scrolling is. A touchpad turns all the time.
                    let far = if self.turned { 8. } else { 40. };
                    all.push(Input::Wheel(0., -far));
                }
                self.turned = turned > 0.;
                self.front = (covers > 0., writes(class));
                let look = Look {
                    at: Pt(x, y),
                    screen: [l, t, w, h],
                    ledge,
                    unit,
                    scale: density,
                    kind: Kind::Other,
                    buttons,
                    held: buttons != 0,
                    keyed: false,
                    walks: (false, false),
                    nudged: 0.,
                    over: false,
                };
                self.last = Some((look, shape as u32));
                self.fresh = true;
            }
            _ => {}
        }
    }
    fn receive(&mut self, all: &mut Vec<Input>) {
        let mut line = String::new();
        while let Some(talk) = &mut self.talk {
            match talk.input.read_line(&mut line) {
                Ok(0) => self.gone(),
                Ok(_) if line.ends_with('\n') => {
                    let whole = std::mem::take(&mut line);
                    self.hear(whole.trim_end(), all);
                    if talk_empty(&self.talk) {
                        return;
                    }
                }
                Ok(_) => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::TimedOut => {
                    if line.is_empty() {
                        return;
                    }
                }
                Err(_) => self.gone(),
            }
        }
    }
    /// Where in the shared file this picture is now.
    fn send(&mut self, frame: &Frame) -> Option<usize> {
        let size = frame.width as usize * frame.height as usize * 4;
        if self.pages.as_ref().is_none_or(|p| p.size < size * 4) {
            self.pages = Some(Pages::new((size * 8).next_multiple_of(4096))?);
            self.say("pages");
        }
        let data = unsafe { std::slice::from_raw_parts(frame.rgba, size) };
        self.pages.as_mut().map(|p| p.put(data))
    }
}
/// Nothing more is waiting on this side.
fn talk_empty(talk: &Option<Talk>) -> bool {
    let Some(talk) = talk else {
        return true;
    };
    if !talk.input.buffer().is_empty() {
        return false;
    }
    use rustix::event::{poll, PollFd, PollFlags, Timespec};
    let mut fds = [PollFd::new(&talk.output, PollFlags::IN)];
    let now = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    !matches!(poll(&mut fds, Some(&now)), Ok(1..))
}

impl Eyes for Gnome {
    fn fds(&self) -> Vec<BorrowedFd<'_>> {
        let mut all = vec![self.door.as_fd()];
        all.extend(self.talk.as_ref().map(|t| t.output.as_fd()));
        all
    }
    fn pump(&mut self, all: &mut Vec<Input>) {
        while let Ok((line, _)) = self.door.accept() {
            // The other side answers within one picture. If it ever stops,
            // the pet must not stop with it.
            let _ = line.set_nonblocking(false);
            let _ = line.set_read_timeout(Some(Duration::from_millis(250)));
            let _ = line.set_write_timeout(Some(Duration::from_millis(250)));
            if let Ok(input) = line.try_clone() {
                self.gone();
                self.seen = true;
                self.talk = Some(Talk {
                    input: BufReader::new(input),
                    output: line,
                });
            }
        }
        if !talk_empty(&self.talk) {
            self.receive(all);
        }
    }
    fn look(&mut self, state: &mut State) -> Option<Look> {
        let all = &mut state.inputs;
        if !std::mem::take(&mut self.fresh) {
            self.say("look");
            let start = Instant::now();
            while !self.fresh && self.talk.is_some() && start.elapsed() < Duration::from_millis(250)
            {
                self.receive(all);
            }
            self.fresh = false;
        }
        let (mut look, shape) = self.last?;
        look.kind = self.kind(shape).unwrap_or(Kind::Other);
        look.buttons |= std::mem::take(&mut self.buttons);
        look.keyed = self
            .keyed
            .is_some_and(|t| t.elapsed() < Duration::from_secs(1));
        Some(look)
    }
    fn front(&mut self) -> (bool, bool) {
        self.front
    }
    fn hide_arrow(&mut self) -> bool {
        if !self.hidden {
            self.hidden = true;
            self.say("arrow 0");
        }
        true
    }
    fn show_arrow(&mut self) {
        if std::mem::take(&mut self.hidden) {
            self.say("arrow 1");
        }
    }
    fn shortcut(&mut self, on: bool) -> bool {
        self.want = on;
        if self.talk.is_none() {
            // It is asked for as soon as somebody listens.
            return true;
        }
        self.keys = None;
        self.say(if on { "keys 1" } else { "keys 0" });
        let start = Instant::now();
        while on && self.keys.is_none() && start.elapsed() < Duration::from_millis(250) {
            if self.talk.is_none() {
                return false;
            }
            self.receive(&mut vec![]);
        }
        !on || self.keys == Some(true)
    }
    fn beat(&mut self, skip: u32) -> bool {
        if self.talk.is_some() {
            self.say(&format!("beat {skip}"));
        }
        self.talk.is_some()
    }
    fn exact(&mut self, on: bool) {
        self.exact = on;
    }
    fn stage(&mut self) -> Option<&mut dyn Stage> {
        Some(self)
    }
    fn note(&mut self) -> Option<Note> {
        // Right after the login, GNOME may still be busy starting.
        let late = self.new || self.since.elapsed() > Duration::from_secs(12);
        let missing = self.talk.is_none() && !self.seen && late;
        missing.then_some(Note::Login)
    }
}
impl Stage for Gnome {
    fn pet(&mut self, at: Pt, frame: &Frame, look: &Look) {
        let at = (at.0 / look.unit * look.unit, at.1);
        if frame.rgba.is_null() {
            self.say(&format!("pet {} {} 0", at.0, at.1));
        } else if let Some(page) = self.send(frame) {
            let (w, h) = (frame.width, frame.height);
            let each = look.scale / look.unit;
            self.say(&format!("pet {} {} {w} {h} {each} {page}", at.0, at.1));
        }
    }
    fn toy(&mut self, at: Pt, frame: &Frame, look: &Look) {
        // Half of the usual size, which never changes.
        let half = 16. * look.unit;
        let away = (at.0 - look.at.0 - half, at.1 - look.at.1 - half);
        if frame.rgba.is_null() {
            self.say(&format!("toy {} {} 0", away.0, away.1));
        } else if let Some(page) = self.send(frame) {
            let (w, h) = (frame.width, frame.height);
            let each = look.scale / look.unit;
            self.say(&format!("toy {} {} {w} {h} {each} {page}", away.0, away.1));
        }
    }
    fn hide_pet(&mut self) {
        self.say("nopet");
    }
    fn hide_toy(&mut self) {
        self.say("notoy");
    }
}
/// Reads the usual way to write bytes as text.
fn decode(text: &str) -> Option<Vec<u8>> {
    let mut out = vec![];
    let (mut bits, mut count) = (0u32, 0);
    for c in text.bytes().filter(|c| *c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = bits << 6 | v as u32;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
        }
    }
    Some(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_becomes_bytes() {
        assert_eq!(decode("UGF3c2tpcA==").unwrap(), b"Pawskip");
        assert_eq!(decode("AAEC/w==").unwrap(), [0, 1, 2, 255]);
        assert!(decode("-").is_none());
    }
    #[test]
    fn other_extensions_stay() {
        let own = format!("'{ID}'");
        assert_eq!(listed("@as []", true).unwrap(), format!("[{own}]"));
        let both = listed("['a@b', 'c@d']", true).unwrap();
        assert_eq!(both, format!("['a@b', 'c@d', {own}]"));
        assert_eq!(listed(&both, true), None);
        assert_eq!(listed(&both, false).unwrap(), "['a@b', 'c@d']");
        assert_eq!(listed("['a@b']", false), None);
    }
    #[test]
    fn each_version_gets_its_own_script() {
        for version in [42, 50] {
            let text = script(version);
            assert!(!text.contains("//@"));
            assert_eq!(text.contains("export default"), version >= 45);
            assert!(about(version).contains(&format!("\"{version}\"")));
        }
    }
}
