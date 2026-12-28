//! Sway, labwc, COSMIC, niri, Hyprland and others. They pass on the place and
//! the picture of the pointer to programs that record the screen. This asks
//! for the pointer alone and never for the screen.
use super::{
    arrow::{self, Arrow, Way},
    camera::{self, Place, Places},
    cursors::{Kind, Picture, Themes},
    shape::Shape,
    shm::Pages,
    trace,
    wayland::{Eyes, Hand, Look, State},
    Input,
};
use crate::model::Pt;
use rustix::fd::BorrowedFd;
use std::time::{Duration, Instant};
use wayland_client::{
    delegate_noop,
    globals::GlobalList,
    protocol::{wl_output::WlOutput, wl_pointer::WlPointer, wl_shm},
    Connection, Dispatch, WEnum,
};
use wayland_protocols::ext::{
    image_capture_source::v1::client::{
        ext_image_capture_source_v1::ExtImageCaptureSourceV1,
        ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1,
    },
    image_copy_capture::v1::client::{
        ext_image_copy_capture_cursor_session_v1::{
            self as cursor, ExtImageCopyCaptureCursorSessionV1,
        },
        ext_image_copy_capture_frame_v1::{self as frame, ExtImageCopyCaptureFrameV1},
        ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1,
        ext_image_copy_capture_session_v1::{self as session, ExtImageCopyCaptureSessionV1},
    },
};

pub struct Capture {
    copies: ExtImageCopyCaptureManagerV1,
    sources: ExtOutputImageCaptureSourceManagerV1,
    pub screens: Vec<Eye>,
    themes: Themes,
}
/// The pointer on one display.
pub struct Eye {
    pub screen: u32,
    follow: ExtImageCopyCaptureCursorSessionV1,
    shots: ExtImageCopyCaptureSessionV1,
    inside: bool,
    /// Pixels on the display.
    at: (i32, i32),
    hot: (i32, i32),
    size: (u32, u32),
    format: Option<wl_shm::Format>,
    shot: Option<(ExtImageCopyCaptureFrameV1, Pages)>,
    ready: bool,
    failed: Option<Instant>,
    pixels: Vec<u32>,
    wide: u32,
    /// What it shows, and whether that is the empty arrow.
    kind: Option<(Kind, bool)>,
}
impl Drop for Eye {
    fn drop(&mut self) {
        if let Some((frame, _)) = self.shot.take() {
            frame.destroy();
        }
        self.shots.destroy();
        self.follow.destroy();
    }
}
impl Capture {
    pub fn add(&mut self, hand: &Hand, id: u32, output: &WlOutput, pointer: &WlPointer) {
        if self.screens.iter().any(|e| e.screen == id) {
            return;
        }
        let source = self.sources.create_source(output, hand, ());
        let follow = self
            .copies
            .create_pointer_cursor_session(&source, pointer, hand, id);
        let shots = follow.get_capture_session(hand, id);
        source.destroy();
        self.screens.push(Eye {
            screen: id,
            follow,
            shots,
            inside: false,
            at: (0, 0),
            hot: (0, 0),
            size: (0, 0),
            format: None,
            shot: None,
            ready: false,
            failed: None,
            pixels: vec![],
            wide: 0,
            kind: None,
        });
    }
}
impl Eye {
    /// Asks for the next picture, which comes when the pointer changes.
    fn ask(&mut self, shm: &wl_shm::WlShm, hand: &Hand) {
        let failed = |t: Instant| t.elapsed() < Duration::from_millis(250);
        if !self.ready || !self.inside || self.shot.is_some() || self.failed.is_some_and(failed) {
            return;
        }
        let Some(format) = self.format else {
            return;
        };
        let Some(page) = Pages::with(shm, hand, self.size, format) else {
            return;
        };
        let frame = self.shots.create_frame(hand, self.screen);
        frame.attach_buffer(&page.buffer);
        frame.damage_buffer(0, 0, self.size.0 as i32, self.size.1 as i32);
        frame.capture();
        self.shot = Some((frame, page));
    }
    /// Nothing before the first picture is there.
    fn look(&mut self, themes: &Themes) -> Option<(Kind, bool)> {
        if self.kind.is_some() {
            return self.kind;
        }
        if self.pixels.is_empty() || self.wide == 0 {
            return None;
        }
        let picture = Picture {
            width: self.wide,
            height: self.pixels.len() as u32 / self.wide,
            hot: (self.hot.0.max(0) as u32, self.hot.1.max(0) as u32),
            pixels: &self.pixels,
        };
        if picture.empty_arrow() {
            self.kind = Some((Kind::Arrow, true));
        } else {
            self.kind = themes.find(&picture).map(|k| (k, false));
        }
        trace(|| {
            let ink = |p: &u32| [' ', '.', '#'][(p >> 24 > 0) as usize + (p >> 24 > 127) as usize];
            let rows: Vec<String> = picture
                .pixels
                .chunks(self.wide as usize)
                .map(|r| r.iter().map(ink).collect())
                .collect();
            let odd = matches!(self.kind, Some((Kind::Other, _)));
            let rows = if odd { rows.join("\n") } else { String::new() };
            format!(
                "shape {}x{} {:?} {:?} {rows}",
                self.wide,
                rows.len(),
                self.kind,
                self.hot
            )
        });
        self.kind
    }
}

/// Desktops that are not GNOME or KDE.
pub struct Outside {
    arrow: Arrow,
    way: Option<Way>,
    /// Hyprland tells only the place, and its screen has to show the rest.
    place: bool,
    shape: Shape,
    places: Places,
    /// Since when nobody tells about the pointer, and what it was before.
    lost: Option<Instant>,
    before: (Kind, bool),
    nudged: Instant,
    last: Pt,
    key: bool,
    ledge: Option<Instant>,
    ledges: Vec<[f32; 3]>,
    bare: bool,
    seen: bool,
    since: Instant,
}
impl Outside {
    pub fn new(globals: &GlobalList, state: &mut State) -> Option<Self> {
        let hand = state.hand.clone();
        let copies = globals.bind(&hand, 1..=1, ()).ok();
        let sources = globals.bind(&hand, 1..=1, ()).ok();
        if let (Some(copies), Some(sources)) = (copies, sources) {
            state.capture = Some(Capture {
                copies,
                sources,
                screens: vec![],
                themes: Themes::default(),
            });
            state.watch_all();
        }
        let way = Way::find();
        let place = state.capture.is_none() && way == Some(Way::Hyprland);
        let places = Places::default();
        if way == Some(Way::Hyprland) {
            // The pet would fly in from the edge with every step otherwise.
            arrow::hypr("keyword layerrule noanim, pawskip");
        }
        (state.capture.is_some() || place).then(|| Self {
            arrow: Arrow::new(way),
            way,
            place,
            shape: Shape::new(way, camera::camera(places.clone())),
            places,
            lost: None,
            before: (Kind::Hidden, false),
            nudged: Instant::now(),
            last: Pt(0., 0.),
            key: false,
            ledge: None,
            ledges: vec![],
            bare: false,
            seen: false,
            since: Instant::now(),
        })
    }
    /// Nobody tells about the pointer any more. Either a program hides it, or
    /// something else takes a picture of the screen. Then the desktop draws
    /// the pointer in another way and forgets to tell. A look at the screen
    /// shows which one it is.
    fn search(&mut self, scale: f32) -> (Kind, bool) {
        const NONE: (Kind, bool) = (Kind::Hidden, false);
        let start = *self.lost.get_or_insert_with(Instant::now);
        if self.before.0 == Kind::Hidden {
            return NONE;
        }
        self.shape
            .look((self.last.0, self.last.1), scale, self.arrow.hiding());
        match self.shape.since(start) {
            None if start.elapsed() < Duration::from_millis(600) => self.before,
            None | Some(Kind::Hidden | Kind::Other) => {
                self.before = NONE;
                NONE
            }
            Some(kind) => {
                if kind == Kind::Arrow && self.nudged.elapsed() > Duration::from_secs(2) {
                    self.nudged = Instant::now();
                    self.arrow.again();
                }
                self.before
            }
        }
    }
    /// Where panels at the bottom begin, with their left and right.
    fn read_ledges(&mut self) {
        let recent = |t: Instant| t.elapsed() < Duration::from_secs(3);
        if self.ledge.is_some_and(recent) {
            return;
        }
        self.ledge = Some(Instant::now());
        self.ledges.clear();
        let number = |v: &serde_json::Value| v.as_f64().unwrap_or(0.) as f32;
        match self.way {
            Some(Way::Sway) => {
                let all = arrow::sway(1, "").unwrap_or_default();
                for space in all.as_array().into_iter().flatten() {
                    let at = &space["rect"];
                    if space["visible"] == true {
                        let left = number(&at["x"]);
                        self.ledges.push([
                            number(&at["y"]) + number(&at["height"]),
                            left,
                            left + number(&at["width"]),
                        ]);
                    }
                }
            }
            Some(Way::Hyprland) => {
                let all = arrow::hypr_json("monitors").unwrap_or_default();
                for one in all.as_array().into_iter().flatten() {
                    let scale = number(&one["scale"]).max(0.1);
                    let left = number(&one["x"]);
                    let end = number(&one["y"]) + number(&one["height"]) / scale;
                    self.ledges.push([
                        end - number(&one["reserved"][3]),
                        left,
                        left + number(&one["width"]) / scale,
                    ]);
                }
            }
            _ => {}
        }
    }
}
/// The shortcut in the words of a desktop, for the program to call back.
fn call() -> Option<String> {
    let program = std::env::current_exe().ok()?;
    let program = program.to_str()?.to_string();
    let plain = |c: char| c.is_alphanumeric() || "/._-+".contains(c);
    let program = if program.chars().all(plain) {
        program
    } else if program.contains(['\'', '"', '\\', '$', '`']) {
        return None;
    } else {
        format!("'{program}'")
    };
    Some(format!("{program} --pause"))
}
/// Whether the settings of sway already use the shortcut.
fn sway_uses(config: &str) -> bool {
    config.lines().any(|line| {
        let line = line.trim().to_ascii_lowercase();
        let mut words = line.split_whitespace();
        if !matches!(words.next(), Some("bindsym" | "bindcode")) {
            return false;
        }
        words.find(|w| !w.starts_with("--")).is_some_and(|keys| {
            let mut keys: Vec<&str> = keys
                .split('+')
                .map(|k| match k {
                    "control" => "ctrl",
                    "alt" => "mod1",
                    k => k,
                })
                .collect();
            keys.sort_unstable();
            keys == ["ctrl", "mod1", "p"]
        })
    })
}

impl Eyes for Outside {
    fn fds(&self) -> Vec<BorrowedFd<'_>> {
        vec![]
    }
    fn pump(&mut self, _: &mut Vec<Input>) {}
    fn look(&mut self, state: &mut State) -> Option<Look> {
        let mut kind = (Kind::Other, false);
        let mut id = None;
        if let Some(capture) = &mut state.capture {
            let themes = capture.themes.clone();
            for eye in &mut capture.screens {
                eye.ask(&state.shm, &state.hand);
                if let (true, Some(on)) = (
                    eye.inside,
                    state.screens.iter().find(|s| s.id() == eye.screen),
                ) {
                    let scale = on.scale();
                    self.last = Pt(
                        on.at[0] as f32 + eye.at.0 as f32 / scale,
                        on.at[1] as f32 + eye.at.1 as f32 / scale,
                    );
                    id = Some(eye.screen);
                    kind = eye.look(&themes).unwrap_or(self.before);
                    self.seen = true;
                }
            }
        }
        if self.place {
            let at = arrow::hypr_json("cursorpos")?;
            let number = |key: &str| at[key].as_f64().map(|v| v as f32);
            self.last = Pt(number("x")?, number("y")?);
            self.seen = true;
        }
        if !self.seen {
            return None;
        }
        let m = self.last;
        let on = state.screens.iter();
        let on = on
            .clone()
            .find(|s| id == Some(s.id()))
            .or(on.clone().find(|s| s.holds(m.0, m.1)))
            .or(state.screens.first())?;
        let places = state.screens.iter().map(|s| Place {
            name: s.name.clone(),
            at: s.at.map(|v| v as f32),
            scale: s.scale(),
        });
        *self.places.lock().unwrap() = places.collect();
        if self.place {
            let hiding = self.arrow.hiding();
            kind = self.shape.look((m.0, m.1), on.scale(), hiding);
            if kind.0 == Kind::Hidden && self.arrow.swapping() {
                kind = (Kind::Arrow, true);
            }
        } else if id.is_none() {
            kind = self.search(on.scale());
        } else {
            (self.lost, self.before) = (None, kind);
        }
        self.bare = kind.1;
        let at = on.at.map(|v| v as f32);
        let end = at[1] + at[3];
        let ledge = self
            .ledges
            .iter()
            .filter(|l| l[1] < at[0] + at[2] && l[2] > at[0])
            .map(|l| l[0])
            .find(|y| *y > at[1] + at[3] / 2. && *y < end - 1.);
        Some(Look {
            at: m,
            screen: at,
            ledge: ledge.unwrap_or(0.),
            unit: 1.,
            scale: on.scale(),
            kind: kind.0,
            buttons: 0,
            held: false,
            keyed: false,
            walks: (false, false),
            nudged: 0.,
            over: false,
        })
    }
    fn front(&mut self) -> (bool, bool) {
        self.read_ledges();
        (false, false)
    }
    fn hide_arrow(&mut self) -> bool {
        if !self.place || self.shape.works() {
            self.arrow.hide(self.bare);
        }
        self.bare
    }
    fn show_arrow(&mut self) {}
    fn rest(&mut self) {
        self.arrow.rest(self.bare);
    }
    fn theme(&self) -> Option<String> {
        self.way.map(|w| w.real().0)
    }
    fn shortcut(&mut self, on: bool) -> bool {
        if on == self.key {
            return true;
        }
        let Some(call) = call() else {
            return false;
        };
        let done = match self.way {
            Some(Way::Sway) if on => {
                let settings = arrow::sway(9, "").unwrap_or_default();
                let used = settings["config"].as_str().is_none_or(sway_uses);
                let line = format!("bindsym Ctrl+Mod1+p exec {call}");
                !used && arrow::sway(0, &line).is_some_and(|v| v[0]["success"] == true)
            }
            Some(Way::Sway) => arrow::sway(0, "unbindsym Ctrl+Mod1+p").is_some(),
            Some(Way::Hyprland) if on => {
                let all = arrow::hypr_json("binds").unwrap_or_default();
                let used = all.as_array().into_iter().flatten().any(|b| {
                    // Control is 4 and Alt is 8.
                    b["modmask"] == 12
                        && b["key"]
                            .as_str()
                            .is_some_and(|k| k.eq_ignore_ascii_case("p"))
                });
                let line = format!("keyword bind CTRL ALT, P, exec, {call}");
                !used && arrow::hypr(&line).is_some_and(|v| v == "ok")
            }
            Some(Way::Hyprland) => arrow::hypr("keyword unbind CTRL ALT, P").is_some(),
            _ => false,
        };
        if done {
            self.key = on;
        }
        done
    }
    fn note(&mut self) -> Option<crate::ui::Note> {
        // A desktop may have the words for it and still not say anything.
        let late = self.since.elapsed() > Duration::from_secs(3);
        (late && !self.seen).then_some(crate::ui::Note::Blind)
    }
}
impl Drop for Outside {
    fn drop(&mut self) {
        if self.key {
            self.shortcut(false);
        }
    }
}

impl State {
    fn eye(&mut self, id: u32) -> Option<&mut Eye> {
        let all = self.capture.as_mut()?.screens.iter_mut();
        all.into_iter().find(|e| e.screen == id)
    }
}
impl Dispatch<ExtImageCopyCaptureCursorSessionV1, u32> for State {
    fn event(
        state: &mut Self,
        _: &ExtImageCopyCaptureCursorSessionV1,
        event: cursor::Event,
        id: &u32,
        _: &Connection,
        _: &Hand,
    ) {
        let Some(eye) = state.eye(*id) else {
            return;
        };
        match event {
            cursor::Event::Enter => {
                trace(|| format!("enters {id}"));
                eye.inside = true;
            }
            cursor::Event::Leave => {
                trace(|| format!("leaves {id}"));
                eye.inside = false;
            }
            cursor::Event::Position { x, y } => {
                eye.at = (x, y);
                // The pet sleeps lightly.
                state.inputs.push(Input::Moved);
            }
            cursor::Event::Hotspot { x, y } => {
                if eye.hot != (x, y) {
                    eye.hot = (x, y);
                    eye.kind = None;
                }
            }
            _ => {}
        }
    }
}
impl Dispatch<ExtImageCopyCaptureSessionV1, u32> for State {
    fn event(
        state: &mut Self,
        _: &ExtImageCopyCaptureSessionV1,
        event: session::Event,
        id: &u32,
        _: &Connection,
        hand: &Hand,
    ) {
        let shm = state.shm.clone();
        let Some(eye) = state.eye(*id) else {
            return;
        };
        match event {
            session::Event::BufferSize { width, height } => {
                eye.size = (width, height);
                eye.format = None;
            }
            session::Event::ShmFormat {
                format: WEnum::Value(format),
            } => {
                // Every desktop has this one for pointers.
                if format == wl_shm::Format::Argb8888 {
                    eye.format = Some(format);
                }
            }
            session::Event::Done => {
                eye.ready = true;
                eye.ask(&shm, hand);
            }
            session::Event::Stopped => eye.ready = false,
            _ => {}
        }
    }
}
impl Dispatch<ExtImageCopyCaptureFrameV1, u32> for State {
    fn event(
        state: &mut Self,
        _: &ExtImageCopyCaptureFrameV1,
        event: frame::Event,
        id: &u32,
        _: &Connection,
        hand: &Hand,
    ) {
        let shm = state.shm.clone();
        let Some(eye) = state.eye(*id) else {
            return;
        };
        match event {
            frame::Event::Ready => {
                if let Some((frame, mut page)) = eye.shot.take() {
                    let all = page.bytes().as_chunks::<4>().0.iter();
                    eye.pixels = all.map(|p| u32::from_le_bytes(*p)).collect();
                    eye.wide = page.size.0;
                    eye.kind = None;
                    frame.destroy();
                }
                eye.ask(&shm, hand);
            }
            frame::Event::Failed { reason } => {
                trace(|| format!("no picture of the pointer {reason:?}"));
                eye.failed = Some(Instant::now());
                if let Some((frame, _)) = eye.shot.take() {
                    frame.destroy();
                }
            }
            _ => {}
        }
    }
}
delegate_noop!(State: ExtImageCopyCaptureManagerV1);
delegate_noop!(State: ExtOutputImageCaptureSourceManagerV1);
delegate_noop!(State: ExtImageCaptureSourceV1);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nobody_loses_a_shortcut() {
        assert!(sway_uses(
            "set $mod Mod4\n  bindsym --release Alt+Control+P exec x"
        ));
        assert!(!sway_uses(
            "bindsym $mod+p exec x\n# bindsym ctrl+alt+p exec x"
        ));
    }
}
