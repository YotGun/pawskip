//! Clicks and the wheel, straight from the mouse. Desktops with Wayland tell
//! them only to the window under the pointer. Reading a mouse needs a
//! permission, which the user gives once. Keyboards are never opened.
use super::{trace, Input};
use rustix::{
    fd::{AsFd, BorrowedFd, OwnedFd},
    fs::{open, Mode, OFlags},
    ioctl::{self, opcode, Getter},
};
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub const RULE: &str = "/etc/udev/rules.d/70-pawskip.rules";
/// Lets the person at the screen read mice and touchpads, and nothing that
/// has the keys of a keyboard.
const ALLOW: &str = r#"set -e
mkdir -p /etc/udev/rules.d
cat >/etc/udev/rules.d/70-pawskip.rules <<'END'
# Written by Pawskip, so that the pet notices clicks and scrolling.
SUBSYSTEM=="input", KERNEL=="event*", ENV{ID_INPUT_KEYBOARD}!="1", ENV{ID_INPUT_MOUSE}=="1", TAG+="uaccess"
SUBSYSTEM=="input", KERNEL=="event*", ENV{ID_INPUT_KEYBOARD}!="1", ENV{ID_INPUT_TOUCHPAD}=="1", TAG+="uaccess"
END
chmod 644 /etc/udev/rules.d/70-pawskip.rules
udevadm control --reload
udevadm trigger --subsystem-match=input --action=change
"#;
const FORBID: &str = r#"rm -f /etc/udev/rules.d/70-pawskip.rules
udevadm control --reload
udevadm trigger --subsystem-match=input --action=change
"#;
fn as_root(script: &str) -> bool {
    let done = Command::new("pkexec")
        .args(["/bin/sh", "-c", script])
        .stdin(Stdio::null())
        .status();
    done.is_ok_and(|s| s.success())
}
pub fn allow() -> bool {
    as_root(ALLOW)
}
/// Takes the permission back, if there is one.
pub fn forbid() -> bool {
    !Path::new(RULE).exists() || as_root(FORBID)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sort {
    Mouse,
    Pad,
}
/// Whether a line of hexadecimal words, the highest first, has this bit.
fn bit(words: &str, n: usize) -> bool {
    let word = words.split_whitespace().rev().nth(n / 64);
    let word = word.and_then(|w| u64::from_str_radix(w, 16).ok());
    word.is_some_and(|w| w >> (n % 64) & 1 == 1)
}
fn sort(keys: &str, moves: &str, places: &str) -> Option<Sort> {
    // Something with letters on it is a keyboard, whatever else it can do.
    if (16..=25).any(|key| bit(keys, key)) || !bit(keys, LEFT as usize) {
        return None;
    }
    if bit(moves, 0) && bit(moves, 1) {
        Some(Sort::Mouse)
    } else if bit(places, SLOT_X as usize) && bit(keys, FINGER) {
        Some(Sort::Pad)
    } else {
        None
    }
}

const LEFT: u16 = 0x110;
const FINGER: usize = 0x145;
const SLOT: u16 = 0x2f;
const SLOT_X: u16 = 0x35;
const SLOT_Y: u16 = 0x36;
const SLOT_ID: u16 = 0x39;

#[derive(Clone, Copy, Default)]
struct Finger {
    down: bool,
    at: (f32, f32),
}
struct Mouse {
    file: OwnedFd,
    name: PathBuf,
    sort: Sort,
    held: u8,
    /// The wheel also reports in fine steps, so the coarse ones do not count.
    fine: bool,
    fingers: [Finger; 8],
    slot: usize,
    /// Steps of a touchpad for each millimeter.
    unit: (f32, f32),
    /// The middle of all fingers, when they went down, how many there were
    /// and how far they went.
    last: Option<(usize, (f32, f32))>,
    tap: Option<(Instant, usize, f32)>,
    /// A tap that is still going on with its button down.
    pressed: bool,
}

/// What the mice did since the last look.
#[derive(Clone, Copy, Default)]
pub struct Used {
    pub buttons: u8,
    pub held: bool,
    pub nudged: f32,
    pub used: bool,
}
#[derive(Default)]
pub struct Mice {
    all: Vec<Mouse>,
    /// Some mouse is there, but it may not be read.
    closed: bool,
    seen: Option<(i64, i64)>,
    checked: Option<Instant>,
    again: u32,
    now: Used,
}

fn range(file: &OwnedFd, axis: u16) -> Option<[i32; 6]> {
    // Value, smallest, largest, noise, flat and steps for each millimeter.
    type All = [i32; 6];
    const X: ioctl::Opcode = opcode::read::<All>(b'E', 0x40 + SLOT_X as u8);
    const Y: ioctl::Opcode = opcode::read::<All>(b'E', 0x40 + SLOT_Y as u8);
    unsafe {
        match axis {
            SLOT_X => ioctl::ioctl(file, Getter::<X, All>::new()),
            _ => ioctl::ioctl(file, Getter::<Y, All>::new()),
        }
    }
    .ok()
}

impl Mice {
    pub fn new() -> Self {
        let mut all = Self::default();
        all.scan();
        all
    }
    pub fn open(&self) -> bool {
        !self.all.is_empty()
    }
    pub fn closed(&self) -> bool {
        self.closed && self.all.is_empty()
    }
    /// Asks for the password of the system and lets the pet feel the mouse.
    pub fn allow(&mut self) {
        std::thread::spawn(allow);
        // Someone has to type a password first.
        self.again = 60;
    }
    fn scan(&mut self) {
        self.checked = Some(Instant::now());
        self.again = self.again.saturating_sub(1);
        let mut closed = false;
        let Ok(folder) = fs::read_dir("/sys/class/input") else {
            return;
        };
        for entry in folder.flatten() {
            let name = entry.file_name();
            if !name.to_string_lossy().starts_with("event") {
                continue;
            }
            let path = Path::new("/dev/input").join(&name);
            if self.all.iter().any(|m| m.name == path) {
                continue;
            }
            let read = |kind: &str| {
                let file = entry.path().join("device/capabilities").join(kind);
                fs::read_to_string(file).unwrap_or_default()
            };
            let Some(sort) = sort(&read("key"), &read("rel"), &read("abs")) else {
                continue;
            };
            let how = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
            let Ok(file) = open(&path, how, Mode::empty()) else {
                closed = true;
                continue;
            };
            trace(|| format!("reads {} as {sort:?}", path.display()));
            let unit = |axis| match range(&file, axis) {
                Some([.., fine]) if fine > 0 => fine as f32,
                // Most touchpads are about ten centimeters wide.
                Some([_, low, high, ..]) if high > low => (high - low) as f32 / 100.,
                _ => 30.,
            };
            let unit = match sort {
                Sort::Pad => (unit(SLOT_X), unit(SLOT_Y)),
                Sort::Mouse => (1., 1.),
            };
            self.all.push(Mouse {
                fine: bit(&read("rel"), 0x0b),
                file,
                name: path,
                sort,
                held: 0,
                fingers: Default::default(),
                slot: 0,
                unit,
                last: None,
                tap: None,
                pressed: false,
            });
        }
        self.closed = closed;
    }
    pub fn fds(&self) -> impl Iterator<Item = BorrowedFd<'_>> {
        self.all.iter().map(|m| m.file.as_fd())
    }
    pub fn pump(&mut self, all: &mut Vec<Input>) {
        if self
            .checked
            .is_none_or(|t| t.elapsed() > Duration::from_secs(2))
        {
            // Something was plugged in, or a permission changed.
            let now = fs::metadata("/dev/input")
                .ok()
                .map(|m| (m.ctime(), m.ctime_nsec()));
            if now != self.seen {
                self.seen = now;
                self.again = self.again.max(3);
            }
            if self.again > 0 {
                self.scan();
            }
            self.checked = Some(Instant::now());
        }
        let now = &mut self.now;
        self.all.retain_mut(|mouse| {
            let mut data = [0u8; 24 * 64];
            loop {
                match rustix::io::read(&mouse.file, &mut data[..]) {
                    Ok(0) => return false,
                    Ok(n) => {
                        for event in data[..n].as_chunks::<24>().0 {
                            let two = |at: usize| u16::from_ne_bytes([event[at], event[at + 1]]);
                            let value = event[20..24].try_into().map(i32::from_ne_bytes);
                            mouse.hear(two(16), two(18), value.unwrap_or(0), now, all);
                        }
                    }
                    Err(rustix::io::Errno::AGAIN) => return true,
                    Err(rustix::io::Errno::INTR) => {}
                    // Unplugged, or somebody else sits at the screen now.
                    Err(_) => return false,
                }
            }
        });
    }
    pub fn look(&mut self) -> Used {
        let mut now = std::mem::take(&mut self.now);
        for mouse in &self.all {
            now.held |= mouse.held != 0;
            now.buttons |= mouse.held;
        }
        now
    }
}
impl Mouse {
    fn hear(&mut self, kind: u16, code: u16, value: i32, now: &mut Used, all: &mut Vec<Input>) {
        now.used = true;
        let step = value as f32;
        match (kind, code) {
            (1, LEFT..=0x112) => {
                let mut button = 1 << (code - LEFT);
                if self.sort == Sort::Pad && self.count() == 2 {
                    // Two fingers on the pad press the right button.
                    button = 2;
                }
                if value == 0 {
                    self.held = 0;
                } else {
                    self.held |= button;
                    now.buttons |= button;
                }
                self.pressed = true;
            }
            (2, 0 | 1) => now.nudged += step.abs(),
            (2, 8) if !self.fine => all.push(Input::Wheel(0., step * 40.)),
            (2, 6) if !self.fine => all.push(Input::Wheel(step * -40., 0.)),
            (2, 0x0b) => all.push(Input::Wheel(0., step / 3.)),
            (2, 0x0c) => all.push(Input::Wheel(step / -3., 0.)),
            (3, SLOT) => self.slot = value.max(0) as usize,
            (3, SLOT_ID) => {
                if let Some(finger) = self.fingers.get_mut(self.slot) {
                    finger.down = value >= 0;
                }
            }
            (3, SLOT_X) => {
                if let Some(finger) = self.fingers.get_mut(self.slot) {
                    finger.at.0 = step / self.unit.0;
                }
            }
            (3, SLOT_Y) => {
                if let Some(finger) = self.fingers.get_mut(self.slot) {
                    finger.at.1 = step / self.unit.1;
                }
            }
            (0, 0) if self.sort == Sort::Pad => self.fingers(now, all),
            _ => {}
        }
    }
    fn count(&self) -> usize {
        self.fingers.iter().filter(|f| f.down).count()
    }
    /// Works out scrolling and taps, which a touchpad does not know itself.
    fn fingers(&mut self, now: &mut Used, all: &mut Vec<Input>) {
        let count = self.count();
        let mut at = (0., 0.);
        for finger in self.fingers.iter().filter(|f| f.down) {
            at.0 += finger.at.0 / count as f32;
            at.1 += finger.at.1 / count as f32;
        }
        let far = match self.last {
            Some((old, from)) if old == count => (at.0 - from.0, at.1 - from.1),
            _ => (0., 0.),
        };
        let length = far.0.abs() + far.1.abs();
        if count == 2 {
            // The page follows the fingers, about four points per millimeter.
            if far.0.abs() > far.1.abs() {
                all.push(Input::Wheel(far.0 * 4., 0.));
            } else if far.1 != 0. {
                all.push(Input::Wheel(0., far.1 * 4.));
            }
        } else if count == 1 {
            now.nudged += length * 4.;
        }
        self.last = (count > 0).then_some((count, at));
        if count > 0 {
            let tap = self.tap.get_or_insert((Instant::now(), count, 0.));
            tap.1 = tap.1.max(count);
            tap.2 += length;
        } else if let Some((since, most, moved)) = self.tap.take() {
            let quick = since.elapsed() < Duration::from_millis(180);
            if quick && moved < 1.5 && !std::mem::take(&mut self.pressed) {
                now.buttons |= [0, 1, 2, 4].get(most).copied().unwrap_or(0);
            }
            self.pressed = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MOUSE: [&str; 3] = ["ffff0000 0 0 0 0", "1943", "0"];
    const PAD: [&str; 3] = ["e520 10000 0 0 0 0", "0", "2e0800000000003"];
    fn made(sort: Sort) -> Mouse {
        Mouse {
            file: fs::File::open("/dev/null").unwrap().into(),
            name: PathBuf::new(),
            sort,
            held: 0,
            fine: false,
            fingers: Default::default(),
            slot: 0,
            unit: (10., 10.),
            last: None,
            tap: None,
            pressed: false,
        }
    }
    #[test]
    fn keyboards_stay_closed() {
        assert_eq!(sort(MOUSE[0], MOUSE[1], MOUSE[2]), Some(Sort::Mouse));
        assert_eq!(sort(PAD[0], PAD[1], PAD[2]), Some(Sort::Pad));
        let letters = "3f000301ff0000 0 0 483ffff17aff32d bfd4444600000000 1 130ff38b17c007 \
                       ffff7bfad941dfff ffbeffdfffeffffe";
        assert_eq!(sort(letters, "3", "0"), None);
        // One device that is both.
        assert_eq!(sort("ffff0000 0 0 0 ffbeffdfffeffffe", "1943", "0"), None);
        for word in ["ID_INPUT_MOUSE", "ID_INPUT_TOUCHPAD"] {
            let line = ALLOW.lines().find(|l| l.contains(word)).unwrap();
            assert!(line.contains(r#"ENV{ID_INPUT_KEYBOARD}!="1""#));
        }
        assert!(ALLOW.contains(RULE) && FORBID.contains(RULE));
    }
    #[test]
    fn a_wheel_turns_up() {
        let (mut mouse, mut now, mut all) = (made(Sort::Mouse), Used::default(), vec![]);
        mouse.hear(2, 8, 1, &mut now, &mut all);
        mouse.hear(1, LEFT + 1, 1, &mut now, &mut all);
        assert!(matches!(all[..], [Input::Wheel(x, y)] if x == 0. && y == 40.));
        assert_eq!((now.buttons, mouse.held), (2, 2));
        mouse.hear(1, LEFT + 1, 0, &mut now, &mut all);
        assert_eq!(mouse.held, 0);
    }
    #[test]
    fn fingers_scroll_and_tap() {
        let (mut pad, mut now, mut all) = (made(Sort::Pad), Used::default(), vec![]);
        let mut put = |all: &mut Vec<Input>, now: &mut Used, slot: i32, id: i32, y: i32| {
            for (code, value) in [(SLOT, slot), (SLOT_ID, id), (SLOT_X, 300), (SLOT_Y, y)] {
                pad.hear(3, code, value, now, all);
            }
            pad.hear(0, 0, 0, now, all);
        };
        put(&mut all, &mut now, 0, 7, 500);
        put(&mut all, &mut now, 0, -1, 500);
        assert_eq!(now.buttons, 1);
        now = Used::default();
        put(&mut all, &mut now, 0, 8, 500);
        put(&mut all, &mut now, 1, 9, 500);
        assert!(all.is_empty());
        for y in [480, 460] {
            put(&mut all, &mut now, 0, 8, y);
            put(&mut all, &mut now, 1, 9, y);
        }
        let sum: f32 = all
            .iter()
            .map(|i| if let Input::Wheel(_, y) = i { *y } else { 0. })
            .sum();
        // Fingers went up by four millimeters, so the page goes down.
        assert_eq!(sum, -16.);
        put(&mut all, &mut now, 0, -1, 460);
        put(&mut all, &mut now, 1, -1, 460);
        assert_eq!(now.buttons, 0);
    }
}
