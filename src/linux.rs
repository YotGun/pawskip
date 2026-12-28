//! The pet on Linux. This file holds what every desktop has in common. How a
//! desktop shows windows and tells about the pointer is behind `Desk`.
mod access;
mod arrow;
mod bus;
mod camera;
mod capture;
mod cursors;
mod files;
mod gnome;
mod kde;
mod mice;
mod news;
mod shape;
mod shm;
mod tray;
mod volume;
mod wayland;
mod x11;
use crate::{
    app::*,
    model::{forget, Pt, HOTKEY, LEAVES, SYSTEM},
    ui::{Note, H, W},
    watch,
};
use cursors::Kind;
use rustix::{
    event::{poll, PollFd, PollFlags, Timespec},
    fd::{AsFd, BorrowedFd, OwnedFd},
};
use std::{
    sync::{
        mpsc::{channel, Receiver, Sender},
        Arc,
    },
    time::{Duration, Instant},
};

const PAGE: &str = "https://github.com/YotGun/pawskip/releases/latest";
const ABOUT: &str = "https://github.com/YotGun/pawskip#linux";

fn cmd(kind: i32) -> i32 {
    paw_input(kind, 0., 0.)
}

/// News from the other threads and from a second start of the program.
pub enum Word {
    Show,
    Quit,
    /// The entry in the menu of the tray icon.
    Pause,
    /// 1 is louder, 2 quieter, 3 muted and 4 no longer muted.
    Volume(i32),
    News(Vec<u8>),
    Wishes(u8),
    /// The desktop saves energy.
    Saver(bool),
    /// The screen is locked.
    Locked(bool),
    /// Something can show the tray icon now, or nothing can any more.
    Tray(bool),
    /// A screen reader wants to know everything.
    Read,
    /// A screen reader uses a control: the command, the control and a number.
    Use(i32, u32, f32),
}
/// Sends a word to the main thread and wakes it.
#[derive(Clone)]
pub struct Line {
    words: Sender<Word>,
    bell: Arc<OwnedFd>,
}
impl Line {
    fn new() -> Option<(Self, Receiver<Word>)> {
        use rustix::event::{eventfd, EventfdFlags};
        let bell = eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK).ok()?;
        let (words, all) = channel();
        let bell = Arc::new(bell);
        Some((Self { words, bell }, all))
    }
    pub fn say(&self, word: Word) {
        if self.words.send(word).is_ok() {
            let _ = rustix::io::write(&*self.bell, &1u64.to_ne_bytes());
        }
    }
}

/// Test builds say what they see: `PAWSKIP_TRACE=1 cargo build`.
fn trace(line: impl FnOnce() -> String) {
    if option_env!("PAWSKIP_TRACE").is_some() {
        thread_local! {static LAST: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };}
        let line = line();
        LAST.with_borrow_mut(|last| {
            if *last != line {
                eprintln!("{line}");
                *last = line;
            }
        });
    }
}

/// What happened on the desktop since the last look.
pub enum Input {
    /// The display starts a new picture.
    Beat,
    /// The mouse moved, which wakes a pet in deep sleep.
    Moved,
    /// 0 is a move, 1 a press and 2 a release, in points on the panel.
    Mouse(i32, f32, f32),
    /// The pointer left the panel.
    Left,
    /// One of the commands for the keyboard, or `ESCAPE`.
    Key(i32),
    /// The X of the desktop, or Alt and F4.
    Close,
    /// The panel has the keyboard from now on, or no longer.
    Focus(bool),
    /// The panel has to be drawn again.
    Stale,
    /// The pet and the toy have to be drawn again.
    Fresh,
    /// Points to the right and up.
    Wheel(f32, f32),
    Shortcut,
    /// The entries of the older tray icon.
    Show,
    Quit,
}
pub const ESCAPE: i32 = -1;

/// One look at the pointer. Places are in the unit of the desktop.
#[derive(Clone, Copy)]
pub struct Look {
    pub at: Pt,
    /// Left, top, width and height of the display under the pointer.
    pub screen: [f32; 4],
    /// How far the space above a panel at the bottom reaches, or zero.
    pub ledge: f32,
    /// Units of the desktop per point.
    pub unit: f32,
    /// Pixels per point.
    pub scale: f32,
    pub kind: Kind,
    /// Left, right and middle, also when it was just a short tap.
    pub buttons: u8,
    pub held: bool,
    /// A key without a shortcut went down within the last second.
    pub keyed: bool,
    /// The walking keys of games are down, without and with the arrows.
    pub walks: (bool, bool),
    /// The mouse moved, whether or not the pointer did.
    pub nudged: f32,
    /// The pointer is over the panel.
    pub over: bool,
}

/// What the pet needs from a desktop.
pub trait Desk {
    fn fds(&self) -> Vec<BorrowedFd<'_>>;
    /// Reads everything that is waiting. An error ends the program.
    fn pump(&mut self, all: &mut Vec<Input>) -> Result<(), String>;
    /// Sends everything that is waiting.
    fn flush(&mut self);
    fn look(&mut self) -> Option<Look>;
    /// Whether the front window covers the display, and whether it is one of
    /// the programs that people write in.
    fn front(&mut self) -> (bool, bool);
    /// Shows the pet with its upper left corner at this place. Without pixels
    /// only its place changes.
    fn pet(&mut self, at: Pt, frame: &Frame, scale: f32);
    /// The same for the toy, but with its middle.
    fn toy(&mut self, at: Pt, frame: &Frame, scale: f32);
    fn hide_pet(&mut self);
    /// Takes the toy away and brings the arrow back.
    fn hide_toy(&mut self);
    /// Hides the arrow of the desktop. Says no where that is impossible.
    fn hide_arrow(&mut self) -> bool;
    /// Nobody needs the arrow hidden, until the next `hide_arrow`.
    fn rest(&mut self) {}
    /// Puts both in front of whatever came last.
    fn raise(&mut self) {}

    fn open(&mut self);
    fn close(&mut self);
    fn is_open(&self) -> bool;
    /// Pixels per point on the panel.
    fn density(&self) -> f32;
    fn panel(&mut self, frame: &Frame, area: [i32; 4]);
    /// The desktop moves the panel along with the pointer.
    fn drag(&mut self);
    fn hand(&mut self, on: bool);
    /// Where the panel is, for screen readers.
    fn place(&self) -> Option<[f64; 4]> {
        None
    }

    /// Owns the shortcut from now on, or gives it back.
    fn shortcut(&mut self, on: bool) -> bool;
    /// Refreshes per second of the display under the pointer.
    fn hz(&self) -> f32;
    /// Asks for one beat, this many refreshes from now. Says no without one.
    fn beat(&mut self, _skip: u32) -> bool {
        false
    }
    /// What the user should know or decide about this desktop.
    fn note(&mut self) -> Option<Note> {
        None
    }
    /// The user lets the pet feel the mouse.
    fn allow(&mut self) {}
    /// A place in the tray for desktops with the older kind.
    fn old_tray(&mut self, _on: bool) {}
}

/// What the last look at the pointer found.
struct Trail {
    at: Pt,
    moved: u32,
    walking: u32,
    free: u32,
    nudged: f32,
    cleared: bool,
    screen: [f32; 4],
    /// Whether the front window covers the display, if someone writes there,
    /// and when that was asked.
    front: (bool, bool, u32),
    raised: u32,
    pet: bool,
    toy: bool,
    keys: bool,
    refused: Option<Instant>,
}

struct Live {
    desk: Box<dyn Desk>,
    line: Line,
    start: Instant,
    trail: Trail,
    reader: access::Reader,
    tray: Option<tray::Icon>,
    locked: bool,
    saver: (bool, u8, Option<Instant>),
    hand: bool,
    drawn: f32,
    /// The card in the panel, those that were answered, and the last check.
    note: Option<Note>,
    told: Vec<Note>,
    noted: Option<Instant>,
}
impl Live {
    fn now(&self) -> u32 {
        // Zero means never in a few places.
        self.start.elapsed().as_millis() as u32 + 1000
    }
    fn show(&mut self) {
        cmd(9);
        files::report_startup();
        self.desk.open();
        self.draw(true);
    }
    fn hide(&mut self) {
        self.desk.close();
        cmd(13);
    }
    /// Follows the setting for the X. The tray icon and the pet outlive the
    /// panel. Returns false when everything ends.
    fn act(&mut self, action: i32) -> bool {
        match action {
            2 => self.hide(),
            3 => return false,
            4 | 5 => {
                files::set_startup(action == 4);
                files::report_startup();
            }
            6 => news::check(self.line.clone()),
            7 => bus::browse(PAGE),
            8 | 9 => self.answer(action == 8),
            _ => {}
        }
        true
    }
    /// Asks or tells what this desktop needs, once the panel is open.
    fn notes(&mut self) {
        let recent = |t: Instant| t.elapsed() < Duration::from_secs(1);
        if !self.desk.is_open() || self.noted.is_some_and(recent) {
            return;
        }
        self.noted = Some(Instant::now());
        let note = self.desk.note().filter(|n| !self.told.contains(n));
        if note != self.note {
            self.note = note;
            paw_note(note);
            self.read();
        }
    }
    fn answer(&mut self, yes: bool) {
        let Some(note) = self.note.take() else {
            return;
        };
        self.told.push(note);
        match note {
            Note::Mice => {
                files::answer();
                if yes {
                    self.desk.allow();
                }
            }
            Note::Login if yes => bus::log_out(),
            Note::Blind if yes => bus::browse(ABOUT),
            _ => {}
        }
    }
    fn draw(&mut self, force: bool) {
        if !self.desk.is_open() {
            return;
        }
        let scale = self.desk.density();
        let force = force || scale != self.drawn;
        if let Some((frame, mut area)) = panel_page(scale, force) {
            if force {
                area = [0, 0, frame.width as i32, frame.height as i32];
            }
            self.desk.panel(&frame, area);
            self.drawn = scale;
        }
    }
    /// Tells a screen reader what changed.
    fn read(&mut self) {
        if let Some(at) = self.desk.place() {
            self.reader.place(at);
        }
        self.reader.update(self.desk.density());
    }
    fn pause(&mut self) {
        cmd(8);
        if let Some(tray) = &self.tray {
            tray.refresh();
        }
    }
    fn input(&mut self, input: Input) -> bool {
        let mut action = 0;
        let (mut focus, mut change) = (false, false);
        match input {
            Input::Mouse(op, x, y) => {
                action = paw_input(op, x, y);
                change = op > 0;
                if action == 1 {
                    self.desk.drag();
                    paw_input(2, x, y);
                    action = 0;
                }
                let hand = cmd(24) != 0;
                if hand != self.hand {
                    self.hand = hand;
                    self.desk.hand(hand);
                }
            }
            Input::Left => {
                paw_input(0, -1., -1.);
            }
            Input::Key(ESCAPE) => self.hide(),
            Input::Key(key) => {
                action = cmd(key);
                (focus, change) = (true, true);
            }
            Input::Close => action = cmd(16),
            Input::Focus(on) => self.reader.focus(on),
            Input::Stale => self.draw(true),
            Input::Fresh => {
                (self.trail.pet, self.trail.toy) = (false, false);
                cmd(12);
            }
            Input::Wheel(x, y) => {
                trace(|| format!("wheel {x} {y}"));
                paw_input(19, x, y);
            }
            Input::Shortcut => {
                self.pause();
                change = true;
            }
            Input::Show => self.show(),
            Input::Quit => return false,
            Input::Beat | Input::Moved => {}
        }
        if focus || change {
            self.read();
        }
        self.act(action)
    }
    fn word(&mut self, word: Word) -> bool {
        match word {
            Word::Show => self.show(),
            Word::Quit => return false,
            Word::Pause => self.pause(),
            Word::Volume(way) => {
                trace(|| format!("volume {way}"));
                paw_input(20, way as f32, 0.);
            }
            Word::News(text) => unsafe { paw_news(text.as_ptr(), text.len() as u32) },
            Word::Wishes(all) => {
                trace(|| format!("wishes {all}"));
                paw_input(29, all as f32, 0.);
            }
            Word::Saver(on) => self.saver = (on, self.saver.1, None),
            Word::Locked(on) => {
                trace(|| format!("locked {on}"));
                self.locked = on;
            }
            Word::Tray(on) => {
                trace(|| format!("tray {on}"));
                self.desk.old_tray(!on);
            }
            Word::Read => self.read(),
            Word::Use(kind, part, value) => {
                let action = if kind == access::SET {
                    access::set(part, value);
                    0
                } else {
                    paw_input(kind, part as f32, value)
                };
                self.read();
                return self.act(action);
            }
        }
        true
    }

    /// The shortcut may belong to another program, and then it stays there.
    fn listen_for_shortcut(&mut self) {
        let want = paw_input(31, HOTKEY as f32, 0.) != 0;
        let trail = &mut self.trail;
        if want == trail.keys {
            return;
        }
        let soon = |t: Instant| t.elapsed() < Duration::from_secs(30);
        if want && trail.refused.is_some_and(soon) {
            return;
        }
        let ok = self.desk.shortcut(want);
        trail.keys = want && ok;
        trail.refused = (!ok).then(Instant::now);
    }
    /// 1 on battery and 2 while the system saves energy.
    fn power(&mut self) {
        let soon = |t: Instant| t.elapsed() < Duration::from_secs(4);
        if self.saver.2.is_some_and(soon) {
            return;
        }
        self.saver.2 = Some(Instant::now());
        let now = if self.saver.0 {
            2
        } else {
            files::on_battery() as u8
        };
        if now != self.saver.1 {
            self.saver.1 = now;
            paw_input(22, now as f32, 0.);
        }
    }

    /// Everything one picture needs. The Windows version does the same.
    fn tick(&mut self) {
        self.power();
        self.notes();
        self.draw(false);
        self.listen_for_shortcut();
        let now = self.now();
        let Some(look) = self.desk.look() else {
            return;
        };
        let m = look.at;
        let old = self.trail.at;
        let moved = (m.0, m.1) != (old.0, old.1);
        if self.trail.screen != look.screen {
            // The pet follows in from the edge the pointer crossed.
            if self.trail.screen[2] > 0. {
                cmd(17);
            }
            self.trail.screen = look.screen;
            self.trail.front.2 = 0;
        }
        if now.wrapping_sub(self.trail.front.2) > 300 {
            let (covers, writes) = self.desk.front();
            self.trail.front = (covers, writes, now);
        }
        let trail = &mut self.trail;
        trail.at = m;
        if moved || look.buttons != 0 {
            trail.moved = now;
        }
        let pause = cmd(10) != 0;
        let leaves = paw_input(31, LEAVES as f32, 0.) != 0;
        let (covers, writes, _) = trail.front;
        let [left, top, wide, high] = look.screen;
        let ledge = if look.ledge > 0. {
            (look.ledge - top) / look.unit
        } else {
            0.
        };
        paw_input(30, 0., ledge);

        let arrow = look.kind == Kind::Arrow;
        let visible = look.kind != Kind::Hidden;
        let busy = look.kind == Kind::Busy;
        let link = look.kind == Kind::Link;
        let known = matches!(look.kind, Kind::Text | Kind::Known) || busy || link;
        let mut flags = 0;
        let mut set = |bit: u32, on: bool| flags |= if on { bit } else { 0 };
        set(watch::MOVED, moved);
        set(watch::HELD, look.held);
        set(watch::VISIBLE, visible);
        set(watch::ARROW, arrow);
        set(watch::KNOWN, known);
        set(watch::CROSS, look.kind == Kind::Cross);
        set(watch::BUSY, busy);
        let away = look.over || pause || self.locked || leaves && covers;
        set(watch::AWAY, away);
        trail.nudged += look.nudged;
        if visible || moved {
            trail.free = now;
            trail.nudged = 0.;
        }
        if visible {
            trail.walking = now;
        } else {
            let game = covers && !writes;
            if !(look.walks.0 || game && look.walks.1) {
                trail.walking = now;
            }
            let walking = now.wrapping_sub(trail.walking) > 600;
            // A mouse that moves without the pointer means that it is locked.
            // A desk that shakes a little does not.
            let locked = now.wrapping_sub(trail.free) > 100 && trail.nudged > 40.;
            set(watch::KEYED, look.keyed);
            set(watch::GAME, locked || walking || game);
        }
        let answer = paw_watch(now, flags);
        trace(|| {
            format!(
                "{:?} show={} toy={} clear={} hold={} buttons={} held={} keyed={} over={} covers={covers} ledge={ledge} scale={} screen={:?}",
                look.kind,
                answer & 1,
                answer >> 1 & 1,
                answer >> 2 & 1,
                answer >> 3 & 1,
                look.buttons,
                look.held,
                look.keyed,
                look.over,
                look.scale,
                look.screen
            )
        });
        let clear = answer & watch::CLEAR != 0;
        trail.cleared = answer & watch::SHOW == 0;
        if trail.cleared {
            if std::mem::take(&mut trail.pet) {
                self.desk.hide_pet();
                cmd(12);
            }
            if std::mem::take(&mut trail.toy) {
                self.desk.hide_toy();
            }
            self.desk.rest();
            return;
        }
        let f = paw_pet(
            (m.0 - left) / look.unit,
            (m.1 - top) / look.unit,
            wide / look.unit,
            high / look.unit,
            look.scale,
            look.buttons,
            clear as i32 | (busy as i32) << 1 | (link as i32) << 2 | (look.keyed as i32) << 3,
        );
        if f.width > 0 {
            let at = Pt(left + f.x * look.unit, top + f.y * look.unit);
            self.desk.pet(at, &f, look.scale);
            trail.pet |= !f.rgba.is_null();
        }
        let plain = cmd(11) == SYSTEM as i32;
        if plain {
            self.desk.rest();
        }
        if answer & watch::HOLD == 0 {
            let toy = arrow && !plain;
            if toy {
                let hidden = self.desk.hide_arrow();
                let f = paw_toy(look.scale, !trail.toy);
                // Next to the arrow if that has to stay.
                let aside = if hidden { 0. } else { 15. };
                let at = Pt(
                    m.0 + (f.x + aside) * look.unit,
                    m.1 + (f.y + aside) * look.unit,
                );
                self.desk.toy(at, &f, look.scale);
                trail.toy = true;
            } else if std::mem::take(&mut trail.toy) {
                self.desk.hide_toy();
            }
        }
        if now.wrapping_sub(trail.raised) >= 30 {
            trail.raised = now;
            self.desk.raise();
        }
    }

    /// Milliseconds between two looks, or zero for every refresh. The same
    /// steps as on Windows.
    fn pace(&self) -> u32 {
        if self.desk.is_open() {
            match cmd(21) {
                0 => 0,
                _ if cmd(10) == 0 && cmd(15) == 0 => 0,
                1 => 33,
                _ => 100,
            }
        } else if cmd(10) != 0 {
            150
        } else if self.trail.cleared {
            // Leave the machine to the game or the video.
            66
        } else {
            match cmd(15) {
                0 => 0,
                1 => 33,
                _ => 250,
            }
        }
    }
    fn run(&mut self, words: Receiver<Word>) -> Result<(), String> {
        let mut inputs = vec![];
        let mut next = Instant::now();
        let mut asked = false;
        loop {
            let pace = self.pace();
            let hz = self.desk.hz().clamp(24., 500.);
            let cap = cmd(23) as f32;
            // Skipping whole refreshes keeps the remaining ones evenly spaced.
            let skip = if cap > 0. {
                (hz / cap).round().max(1.)
            } else {
                1.
            };
            let gap = match pace {
                0 => Duration::from_secs_f32(skip / hz),
                _ => Duration::from_millis(pace as u64),
            };
            next = next.min(Instant::now() + gap);
            let beats = pace == 0 && (asked || self.desk.beat(skip as u32));
            asked = beats;
            // A display that is off sends no beats, so there is a limit.
            let until = if beats { next + gap * 2 } else { next };
            self.desk.flush();
            let wait = until.saturating_duration_since(Instant::now());
            let wait = Timespec {
                tv_sec: wait.as_secs() as _,
                tv_nsec: wait.subsec_nanos() as _,
            };
            {
                let bell = self.line.bell.clone();
                let mut fds: Vec<_> = self
                    .desk
                    .fds()
                    .into_iter()
                    .map(|fd| PollFd::from_borrowed_fd(fd, PollFlags::IN))
                    .collect();
                fds.push(PollFd::from_borrowed_fd(bell.as_fd(), PollFlags::IN));
                match poll(&mut fds, Some(&wait)) {
                    Ok(_) | Err(rustix::io::Errno::INTR) => {}
                    Err(e) => return Err(e.to_string()),
                }
                let _ = rustix::io::read(&*bell, &mut [0u8; 8]);
            }
            self.desk.pump(&mut inputs)?;
            let mut due = false;
            for input in inputs.drain(..) {
                if matches!(input, Input::Beat) {
                    asked = false;
                    due = true;
                }
                // In deep sleep the mouse wakes the pet at once.
                due |= pace == 250;
                if !self.input(input) {
                    return Ok(());
                }
            }
            for word in words.try_iter() {
                due = true;
                if !self.word(word) {
                    return Ok(());
                }
            }
            if due || Instant::now() >= until {
                asked &= !due;
                next = Instant::now() + gap;
                self.tick();
            }
        }
    }
}

/// Connects to the desktop that this session runs.
fn desk() -> Result<Box<dyn Desk>, String> {
    let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    let mut why = String::new();
    if set("WAYLAND_DISPLAY") || set("WAYLAND_SOCKET") || !set("DISPLAY") {
        match wayland::Way::new() {
            Ok(way) => return Ok(Box::new(way)),
            Err(e) => why = e,
        }
    }
    match x11::X::new() {
        Ok(x) => Ok(Box::new(x)),
        Err(_) if !set("DISPLAY") => Err(format!("No desktop to show the pet on: {why}")),
        Err(e) => Err(e),
    }
}

/// Shows everything once, for the automatic tests.
fn smoke(live: &mut Live) -> Result<(), String> {
    live.show();
    let start = Instant::now();
    let mut inputs = vec![];
    while start.elapsed() < Duration::from_millis(1500) {
        live.desk.pump(&mut inputs)?;
        inputs.clear();
        live.tick();
        live.desk.flush();
        std::thread::sleep(Duration::from_millis(10));
    }
    let f = paw_pet(350., 280., 800., 600., 1., 0, 0);
    live.desk.pet(Pt(10., 10.), &f, 1.);
    let t = paw_toy(1., true);
    live.desk.toy(Pt(120., 120.), &t, 1.);
    live.desk.hide_pet();
    live.desk.hide_toy();
    let parts = (0..).take_while(|i| paw_part(*i).w > 0.).count();
    live.hide();
    live.desk.flush();
    println!("Pawskip smoke: controls={parts}");
    if parts < 3 {
        return Err("The panel has too few controls".into());
    }
    Ok(())
}

const HELP: &str = "\
Pawskip, a small pet that chases your pointer.

  pawskip               starts the pet, or opens the panel if it is running
  pawskip --startup     starts it without the panel
  pawskip --pause       pauses the pet or wakes it up, for a shortcut of your own
  pawskip --quit        ends the running copy
  pawskip --feel        lets the pet notice clicks and scrolling on Wayland
  pawskip --uninstall   ends it and deletes everything it saved
  pawskip --version     prints the version";

fn start() -> Result<(), String> {
    let arg = std::env::args().nth(1).unwrap_or_default();
    match arg.as_str() {
        "--version" => {
            println!("Pawskip {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        "--help" | "-h" => {
            println!("{HELP}");
            return Ok(());
        }
        "--quit" => {
            files::tell("quit");
            return Ok(());
        }
        "--pause" => {
            files::tell("pause");
            return Ok(());
        }
        "--feel" => {
            let done = mice::allow();
            return done
                .then_some(())
                .ok_or("The permission was not given".into());
        }
        // Started by the program itself.
        "--guard" => {
            arrow::guard();
            return Ok(());
        }
        "--uninstall" => return uninstall(),
        _ => {}
    }
    let smoke_test = arg == "--smoke-test";
    let (line, words) = Line::new().ok_or("Could not create an event")?;
    let _only = if smoke_test {
        None
    } else {
        match files::Only::new(line.clone()) {
            Some(only) => Some(only),
            None => {
                if arg != "--startup" {
                    files::tell("show");
                }
                return Ok(());
            }
        }
    };
    let desk = desk()?;
    let mut live = Live {
        desk,
        reader: access::Reader::new(line.clone()),
        line: line.clone(),
        start: Instant::now(),
        trail: Trail {
            at: Pt(f32::MIN, 0.),
            moved: 0,
            walking: 0,
            free: 0,
            nudged: 0.,
            cleared: false,
            screen: [0.; 4],
            front: (false, false, 0),
            raised: 0,
            pet: false,
            toy: false,
            keys: false,
            refused: None,
        },
        tray: None,
        locked: false,
        saver: (false, 0, None),
        hand: false,
        drawn: 0.,
        note: None,
        told: vec![],
        noted: None,
    };
    if smoke_test {
        return smoke(&mut live);
    }
    bus::listen(line.clone());
    volume::listen(line.clone());
    live.tray = tray::Icon::new(line);
    // A program without a package may have moved since the last start.
    files::settle();
    files::report_startup();
    if arg != "--startup" {
        live.show();
    }
    let end = live.run(words);
    live.desk.hide_pet();
    live.desk.hide_toy();
    live.desk.close();
    live.desk.flush();
    end
}

/// Ends a running copy and removes everything it saved on this computer. The
/// program itself is a single file, which the user deletes.
fn uninstall() -> Result<(), String> {
    use std::io::{IsTerminal, Write};
    let quiet = std::env::args().nth(2).as_deref() == Some("--quiet");
    if !quiet {
        if !std::io::stdin().is_terminal() {
            return Err("Run this in a terminal, or add --quiet".into());
        }
        print!("This ends Pawskip, turns off its start at login and deletes its settings. Continue? [y/N] ");
        let _ = std::io::stdout().flush();
        let mut answer = String::new();
        let _ = std::io::stdin().read_line(&mut answer);
        if !matches!(answer.trim(), "y" | "Y" | "yes" | "Yes") {
            return Ok(());
        }
    }
    files::tell("quit");
    if !files::gone() {
        return Err("Pawskip is still running. Please quit it and try again.".into());
    }
    files::remove();
    arrow::remove();
    gnome::remove();
    if !mice::forbid() {
        eprintln!(
            "The permission to read the mouse is still there: {}",
            mice::RULE
        );
    }
    forget();
    if !quiet {
        println!("Pawskip is off and its settings are gone. You can now delete the program.");
    }
    Ok(())
}

pub fn run() {
    if let Err(why) = start() {
        eprintln!("Pawskip: {why}");
        std::process::exit(1);
    }
}

/// The size of the panel in points.
pub const SIZE: (f32, f32) = (W, H);
