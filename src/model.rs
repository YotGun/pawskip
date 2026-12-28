use crate::{
    figure::{self, Act, Antic, Key, NUDGES, TAP},
    rig::TILT,
};
use std::{
    f32::consts::{PI, TAU},
    fs,
    ops::{Add, Mul, Sub},
    path::PathBuf,
};

pub const PETS: [&str; 16] = [
    "Tabby",
    "Ginger",
    "Tuxedo",
    "Bunny",
    "Calico",
    "Siamese",
    "Smoky",
    "Snow bunny",
    "White husky",
    "Lab mix",
    "Golden",
    "Shiba",
    "Corgi",
    "Beagle",
    "Dalmatian",
    "Poodle",
];
/// Whether that companion is a rabbit.
pub fn bunny(pet: usize) -> bool {
    matches!(pet, 3 | 7)
}
/// Whether that companion is a dog.
pub fn dog(pet: usize) -> bool {
    pet >= WHITE_HUSKY
}
pub const WHITE_HUSKY: usize = 8;
/// The panel shows one kind at a time. Saved files keep the older numbers.
pub const KINDS: [(&str, &[usize]); 3] = [
    ("Cats", &[0, 1, 2, 4, 5, 6]),
    ("Dogs", &[8, 9, 10, 11, 12, 13, 14, 15]),
    ("Bunnies", &[3, 7]),
];
pub fn kind(pet: usize) -> usize {
    KINDS.iter().position(|k| k.1.contains(&pet)).unwrap_or(0)
}
pub const HATS: [&str; 12] = [
    "None",
    "Bunny hood",
    "Strawberry",
    "Blue bow",
    "Frog",
    "Sprout",
    "Crown",
    "Party hat",
    "Beanie",
    "Wizard",
    "Daisies",
    "Santa",
];
pub const COLLARS: [&str; 7] = [
    "None",
    "Red bowtie",
    "Blue bowtie",
    "Bell band",
    "Bandana",
    "Pearls",
    "Coffee tag",
];
/// The first collar everyone wears, and the one of the white husky.
pub const BOWTIE: usize = 1;
pub const LATTE: usize = 6;
pub const TOYS: [&str; 8] = [
    "Ball",
    "Yarn",
    "Mouse",
    "Fish",
    "Feather",
    "System",
    "Butterfly",
    "Laser dot",
];
/// The usual arrow instead of a toy.
pub const SYSTEM: usize = 5;
/// The arrow comes last on the panel.
pub const TOY_ORDER: [usize; 8] = [0, 1, 2, 3, 4, 6, 7, 5];
/// How the pet moves.
pub const MOVES: [&str; 2] = ["Follow", "Chase"];
/// What the X on the panel does.
pub const CLOSING: [&str; 2] = [
    if cfg!(target_os = "macos") {
        "Hide to Dock"
    } else {
        "Hide to tray"
    },
    "Quit",
];
pub const THEMES: [&str; 3] = ["Auto", "Light", "Dark"];

/// Switches on the second page of the panel.
pub const TRICKS: usize = 0;
pub const DIZZY: usize = 1;
pub const ROLLS: usize = 2;
pub const TALKS: usize = 3;
pub const TYPES: usize = 4;
pub const LEAVES: usize = 5;
/// This one is on the last page.
pub const HOTKEY: usize = 6;
pub const HABITS: [(&str, &str); 7] = [
    ("Idle tricks", "Plays, stretches and grooms while you rest"),
    ("Dizzy spells", "Gets dizzy when you shake the pointer hard"),
    (
        "Scroll rolls",
        "Rolls or chases its tail while a page moves",
    ),
    ("Chatty", "Says something when the volume changes"),
    ("Typing buddy", "Sits up and watches while you type"),
    (
        "Hide in full screen",
        "Leaves while an app fills the display",
    ),
    (
        "Pause shortcut",
        if cfg!(windows) {
            "Ctrl + Alt + F9 works in every program"
        } else if cfg!(target_os = "linux") {
            // Linux switches to another terminal with the F keys.
            "Ctrl + Alt + P works in every program"
        } else {
            "Control + Option + P works in every app"
        },
    ),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub pet: usize,
    pub hat: usize,
    pub toy: usize,
    /// Zero is none and one is the red bowtie.
    pub collar: usize,
    pub size: u8,
    /// The X quits instead of hiding the panel.
    pub quit: bool,
    /// Runs after the pointer at its own speed instead of keeping up.
    pub chase: bool,
    /// The question about starting with the computer was answered.
    pub asked: bool,
    /// One switch for each entry of `HABITS`.
    pub on: [bool; HABITS.len()],
    /// An index into `THEMES`.
    pub theme: usize,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            pet: 0,
            hat: 0,
            toy: 0,
            collar: 1,
            size: 72,
            quit: false,
            chase: true,
            asked: false,
            on: std::array::from_fn(|i| i != LEAVES),
            theme: 0,
        }
    }
}

fn location() -> Option<PathBuf> {
    #[cfg(windows)]
    let root = PathBuf::from(std::env::var_os("APPDATA")?);
    #[cfg(target_os = "macos")]
    let root = PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support");
    #[cfg(target_os = "linux")]
    let root = match std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from) {
        Some(folder) if folder.is_absolute() => folder,
        _ => PathBuf::from(std::env::var_os("HOME")?).join(".config"),
    };
    Some(root.join("Pawskip").join("preferences"))
}
/// Deletes the settings for good. The folder stays if anything else is in it.
#[cfg(not(target_os = "macos"))]
pub fn forget() {
    if let Some(file) = location() {
        let _ = std::fs::remove_file(&file);
        let _ = file.parent().map(std::fs::remove_dir);
    }
}
impl Settings {
    pub const MIN: u8 = 44;
    pub const MAX: u8 = 140;
    /// Earlier versions had a slider here, and its last step had no limit.
    const FOLLOW: usize = 18;
    /// Where each switch is saved. An earlier version kept another one at 5.
    const BITS: [usize; HABITS.len()] = [0, 1, 2, 3, 4, 6, 7];
    /// Top speed in points per second. Nothing means that it always keeps up.
    pub fn top(self) -> Option<f32> {
        self.chase.then_some(700.)
    }
    fn parse(s: &str) -> Option<Self> {
        let mut values = s.split_whitespace().map(str::parse::<usize>);
        let mut next = || values.next()?.ok();
        let (pet, hat, toy, collar, size) = (next()?, next()?, next()?, next()?, next()?);
        if pet >= PETS.len() || hat >= HATS.len() || toy >= TOYS.len() || collar >= COLLARS.len() {
            return None;
        }
        Some(Self {
            pet,
            hat,
            toy,
            collar,
            size: size.clamp(Self::MIN as _, Self::MAX as _) as u8,
            // Missing from files saved by earlier versions.
            quit: next() == Some(1),
            chase: next().is_none_or(|v| v < Self::FOLLOW),
            asked: next() == Some(1),
            on: next().map_or(Self::default().on, |v| {
                Self::BITS.map(|bit| v >> bit & 1 == 1)
            }),
            theme: next().filter(|v| *v < THEMES.len()).unwrap_or(0),
        })
    }
    pub fn load() -> Self {
        location()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| Self::parse(&s))
            .unwrap_or_default()
    }
    pub fn save(self) {
        // Tests must not touch the pet of whoever runs them.
        if cfg!(test) {
            return;
        }
        if let Some(p) = location() {
            let _ = fs::create_dir_all(p.parent().unwrap());
            let tmp = p.with_extension("tmp");
            let data = format!(
                "{} {} {} {} {} {} {} {} {} {}\n",
                self.pet,
                self.hat,
                self.toy,
                self.collar,
                self.size,
                self.quit as u8,
                if self.chase { 5 } else { Self::FOLLOW },
                self.asked as u8,
                (self.on.iter().zip(Self::BITS)).fold(0, |v, (on, bit)| v | (*on as usize) << bit),
                self.theme
            );
            if fs::write(&tmp, data).is_ok() {
                let _ = fs::rename(tmp, p);
            }
        }
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Pt(pub f32, pub f32);
impl Pt {
    pub fn len(self) -> f32 {
        self.0.hypot(self.1)
    }
    fn unit(self) -> Self {
        self * (1. / self.len().max(0.0001))
    }
}
impl Add for Pt {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self(self.0 + b.0, self.1 + b.1)
    }
}
impl Sub for Pt {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self(self.0 - b.0, self.1 - b.1)
    }
}
impl Mul<f32> for Pt {
    type Output = Self;
    fn mul(self, a: f32) -> Self {
        Self(self.0 * a, self.1 * a)
    }
}

pub fn smooth(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// What the pet is allowed to do besides following.
#[derive(Clone, Copy, Debug)]
pub struct Rules {
    pub tricks: bool,
    pub dizzy: bool,
    pub rolls: bool,
    pub talks: bool,
    pub types: bool,
    /// The system asks for less motion.
    pub still: bool,
}
impl Rules {
    pub fn new(s: Settings, still: bool) -> Self {
        Self {
            tricks: s.on[TRICKS] && !still,
            dizzy: s.on[DIZZY] && !still,
            rolls: s.on[ROLLS] && !still,
            talks: s.on[TALKS],
            types: s.on[TYPES],
            still,
        }
    }
}
/// What the pet has to say about the volume.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Say {
    #[default]
    Meow,
    Chirp,
    Small,
    Note,
    Hush,
}

/// Follows the pointer like a toy on a string and picks what to do next.
/// Positions are display points with y going down. `pos` is under the feet.
pub struct Chase {
    pub pos: Pt,
    pub act: Act,
    prev: Option<Pt>,
    pressed: bool,
    quiet: f32,
    speed: f32,
    swing: f32,
    turns: Vec<(f32, f32)>,
    hold: f32,
    /// Top speed in points per second.
    pub top: Option<f32>,
    /// There is a toy to play with instead of the plain arrow.
    pub toy: bool,
    vel: Pt,
    crossed: bool,
    antic: Antic,
    round: usize,
    push: Pt,
    linger: f32,
    stroked: f32,
    /// Buttons that are down. 1 is left, 2 is right and 4 is the middle one.
    pub buttons: u8,
    held: u8,
    /// The system is busy, so the pet waits with the pointer.
    pub load: bool,
    gripped: Option<Pt>,
    dragging: bool,
    peak: f32,
    purr: f32,
    /// The turn that is still owed to the page, in radians.
    scroll: f32,
    /// Seconds since the page last moved.
    rolled: f32,
    /// Points scrolled lately, so that a resting finger rolls nothing.
    nudge: f32,
    /// Which way the ball turns.
    way: f32,
    /// Speed limit while a following pet catches up after a stop.
    rush: f32,
    galloping: bool,
    /// Speed over the last moments, which picks the gait.
    pace: f32,
    /// Seconds at top speed, and what is left of the slide that ends it.
    sprint: f32,
    skid: f32,
    /// Seconds asleep.
    nap: f32,
    pub rules: Rules,
    pub pet: usize,
    /// Someone is typing.
    pub typing: bool,
    /// Seconds of steady typing.
    typed: f32,
    /// The pointer is over a link.
    pub link: bool,
    /// Height of the upper edge of a taskbar or Dock to sit on.
    pub ledge: Option<f32>,
    /// Seconds left of rolling sideways.
    sideways: f32,
    last_vel: Pt,
    last_yaw: f32,
    wobble: (f32, f32, f32),
    words: usize,
    /// Seconds a dog keeps digging after quick clicks.
    digging: f32,
    /// Who was drawn last, and in which pose.
    shown: Option<(usize, Key)>,
}
/// Clicks this close together go to alternating paws.
const COMBO: f32 = 0.5;
/// After this long asleep the pet lies perfectly still, so nothing is drawn.
const DEEP: f32 = 40.;
/// First speed of a following pet that has to get up.
const RUSH: f32 = 900.;
/// Seconds of rest before the pet thinks of something to do.
const START: f32 = 0.75;
/// Games with the toy alternate with quieter habits.
const GAMES: [Antic; 6] = [
    Antic::Push,
    Antic::Wash,
    Antic::Pounce,
    Antic::Scratch,
    Antic::Push,
    Antic::Stretch,
];
/// Everyone has their own favorites.
fn games(pet: usize) -> [Antic; 6] {
    use Antic::*;
    match pet {
        // Ginger takes it easy.
        1 => [Push, Stretch, Wash, Push, Stretch, Scratch],
        // Tuxedo and Siamese are hunters.
        2 | 5 => [Pounce, Wash, Push, Pounce, Scratch, Stretch],
        3 | 7 => [Push, Wash, Stretch, Pounce, Scratch, Push],
        // Huskies, the Shiba and the poodle are a bit above it all.
        8 | 11 | 15 => [Push, Stretch, Pounce, Wash, Scratch, Stretch],
        // The other dogs want to play.
        9.. => [Pounce, Push, Wash, Pounce, Scratch, Push],
        _ => GAMES,
    }
}
const QUIET: [Antic; 3] = [Antic::Wash, Antic::Scratch, Antic::Stretch];
impl Default for Chase {
    fn default() -> Self {
        Self {
            pos: Pt::default(),
            act: Act {
                tap: 9.,
                past: 9.,
                startle: 9.,
                yaw: 0.45,
                ..Act::default()
            },
            prev: None,
            pressed: false,
            quiet: 0.,
            speed: 0.,
            swing: 0.,
            turns: vec![],
            hold: 0.,
            top: None,
            toy: false,
            vel: Pt::default(),
            crossed: false,
            antic: Antic::None,
            round: 0,
            push: Pt::default(),
            linger: 0.,
            stroked: 0.,
            buttons: 0,
            held: 0,
            load: false,
            gripped: None,
            dragging: false,
            peak: 0.,
            purr: 0.,
            scroll: 0.,
            rolled: 9.,
            nudge: 0.,
            way: 1.,
            rush: RUSH,
            galloping: false,
            pace: 0.,
            sprint: 0.,
            skid: 0.,
            nap: 0.,
            rules: Rules::new(Settings::default(), false),
            pet: 0,
            typing: false,
            typed: 0.,
            link: false,
            ledge: None,
            sideways: 0.,
            last_vel: Pt::default(),
            last_yaw: 0.45,
            wobble: (0., 0., 0.),
            words: 0,
            digging: 0.,
            shown: None,
        }
    }
}

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

impl Chase {
    /// The pointer went to another display. The pet follows from the side it
    /// came from instead of crossing the whole new display.
    pub fn cross(&mut self) {
        self.crossed = true;
    }
    /// Ends a nap with a small hop, for anything but the pointer itself.
    fn rouse(&mut self) {
        if self.act.lie > 0.5 {
            self.act.startle = 0.;
        }
        self.nap = 0.;
        self.quiet = self.quiet.min(0.3);
        self.antic = Antic::None;
    }
    /// The page scrolled, so the pet curls up and rolls along.
    pub fn scroll(&mut self, x: f32, y: f32) {
        if !self.rules.rolls {
            return;
        }
        let side = x.abs() > y.abs() * 1.5;
        self.nudge = (self.nudge + x.abs().max(y.abs())).min(8.);
        if self.nudge < 4. {
            return;
        }
        // Rolling sideways, it follows its nose or goes back from there.
        let amount = if side {
            self.sideways = 0.8;
            x * self.act.yaw.signum()
        } else {
            y
        };
        // The other way round, it turns back at once.
        if self.scroll * amount < 0. {
            self.scroll = 0.;
        }
        self.scroll = (self.scroll + amount * 0.045).clamp(-9., 9.);
        self.way = amount.signum();
        self.rolled = 0.;
        self.rouse();
    }
    /// The volume changed, so the pet has something to say. `way` is 1 for
    /// louder, 2 for quieter, 3 for muted and 4 for no longer muted.
    pub fn meow(&mut self, way: i32) {
        if !self.rules.talks {
            return;
        }
        // One word lasts through a whole row of volume steps.
        let going = self.act.meow > 0.2 && self.act.meow < 1.2;
        let same = (way == 3) == (self.act.say == Say::Hush);
        if going && same {
            // Right before the second bark.
            self.act.meow = self.act.meow.max(0.8);
        } else {
            self.act.meow = 1.3;
            self.act.say = match way {
                2 => Say::Small,
                3 => Say::Hush,
                4 => Say::Chirp,
                _ => [Say::Meow, Say::Chirp, Say::Meow, Say::Note][self.words % 4],
            };
            self.words += 1;
        }
        self.rouse();
    }
    pub fn crossing(&self) -> bool {
        self.crossed
    }
    /// How far the pet has rolled the toy away from the click point.
    pub fn push(&self) -> Pt {
        self.push
    }
    /// Sitting or lying without anything quick going on.
    pub fn calm(&self) -> bool {
        let q = &self.act;
        q.sit > 0.95 && q.scratch < 0.05 && q.curl <= 0. && q.tap > 1. && q.tumble <= 0.
    }
    /// Fast asleep, so only slow breathing is left to draw.
    pub fn asleep(&self) -> bool {
        let q = &self.act;
        q.curl <= 0.
            && q.meow <= 0.
            && q.doze > 0.99
            && q.lie > 0.99
            && q.tap > 1.
            && q.startle > 1.
            && q.run + q.walk < 0.01
    }
    /// Asleep for so long that the picture does not change anymore.
    pub fn deep(&self) -> bool {
        self.nap > DEEP
    }
    /// How far a tapped toy is pressed flat, from 0 to 1.
    pub fn squash(&self) -> f32 {
        let t = self.act.tap;
        if self.act.antic == Antic::Pounce {
            let t = self.act.at;
            return smooth((t - 1.0) / 0.05) * (1. - smooth((t - 1.42) / 0.12));
        }
        if self.act.hold && t > 0.13 {
            1.
        } else {
            smooth((t - 0.10) / 0.05) * (1. - smooth((t - 0.23) / 0.09))
        }
    }
    pub fn step(&mut self, dt: f32, mouse: Pt, screen: Pt, size: f32, down: bool, precision: bool) {
        let dt = dt.clamp(0.001, 0.1);
        let before = self.act;
        let k = size / 100.;
        let depth = TILT.sin();
        let dog = dog(self.pet);
        let gap = if precision { 60. } else { 50. };
        if self.prev.is_none() {
            // Arrive beside the pointer on the side with more room.
            let side = if mouse.0 > screen.0 * 0.5 { -1. } else { 1. };
            self.pos = mouse + Pt(side * gap * 0.75, -gap * 0.36) * k;
            self.act.yaw = -side * 0.8;
        }
        if std::mem::take(&mut self.crossed) {
            if let Some(p) = self.prev {
                // Just out of sight at most, so it always runs in from an edge.
                let at = mouse + (self.pos - p);
                self.pos = Pt(
                    at.0.clamp(-size * 0.7, screen.0 + size * 0.7),
                    at.1.clamp(0., screen.1 + size * 0.9),
                );
                self.prev = Some(mouse);
            }
        }
        let shift = self.prev.map_or(Pt::default(), |p| mouse - p);
        self.prev = Some(mouse);
        let asleep = self.act.lie > 0.5;
        if self.nap > DEEP {
            // Nothing moves right now, so the clock may start over. That
            // keeps it precise even when the pet runs for weeks.
            self.act.t = self.act.t.rem_euclid(256.);
            self.turns.clear();
        }
        let moved = shift.len() > 0.2;
        if moved {
            if asleep && shift.len() > 0.6 {
                self.act.startle = 0.;
            }
            self.quiet = 0.;
            self.antic = Antic::None;
        } else {
            self.quiet += dt;
        }
        let fresh = self.buttons & !self.held;
        self.held = self.buttons;
        let tapped = fresh != 0 || (down && !self.pressed);
        self.pressed = down;
        // Moving with the button down drags something, and the pet helps.
        if !down || precision {
            self.gripped = None;
            self.dragging = false;
        } else {
            let from = *self.gripped.get_or_insert(mouse);
            self.dragging |= (mouse - from).len() > 8.;
        }
        let q = &mut self.act;
        q.t += dt;
        q.tap += dt;
        q.past += dt;
        q.startle += dt;
        self.hold = if down { self.hold + dt } else { 0. };
        q.hold = self.hold > 0.15 && self.quiet > 0.05 && q.drag < 0.2;
        if tapped {
            // Each button has its own paw and the middle one takes both.
            // Quick clicks take turns, while the other paw finishes its swing.
            let (left, both) = (q.left, q.both);
            let combo = q.tap < COMBO && !both && fresh & 4 == 0;
            q.left = match fresh {
                _ if combo => !left,
                0 => !left,
                b => b & 1 != 0,
            };
            q.past = if combo { q.tap } else { 9. };
            if combo {
                self.digging = 0.55;
            }
            q.both = fresh & 4 != 0;
            q.tap = 0.;
            if asleep {
                q.startle = 0.;
            }
            self.quiet = 0.;
            self.antic = Antic::None;
        }

        self.digging = (self.digging - dt).max(0.);
        let dig = (self.digging > 0. && !self.dragging) as u8 as f32;
        q.dig += (dig - q.dig) * (1. - (-dt * 16.).exp());

        // Hard shaking spins the pet until it drops. Gentle shaking tickles.
        let quick = shift.0.abs() > 180. * dt;
        let flips = shift.0 * self.swing < 0. && quick;
        self.peak = self.peak.max(shift.0.abs() / dt);
        if flips {
            self.turns.push((q.t, self.peak));
            self.peak = 0.;
        }
        if quick {
            self.swing = shift.0;
        }
        self.turns.retain(|t| q.t - t.0 < 1.6);
        let hard = self
            .turns
            .iter()
            .filter(|t| q.t - t.0 < 0.85 && t.1 > 1000.)
            .count();
        let soft = self.turns.iter().filter(|t| t.1 <= 1000.).count();
        self.purr = (self.purr - dt).max(0.);
        if soft >= 5 && hard < 2 && self.purr <= 0. && q.tumble <= 0. && !down {
            self.purr = 2.4;
            self.turns.clear();
        }
        // Someone who is still dizzy cannot fall over again.
        if self.rules.dizzy && hard >= 6 && q.tumble <= 0. && q.dizzy <= 0. {
            q.tumble = 1.;
            q.dizzy = 1.;
            self.purr = 0.;
            self.turns.clear();
        }
        q.tumble = (q.tumble - dt / 3.2).max(0.);
        if q.tumble <= 0. {
            // The world keeps turning for a moment after it gets up.
            q.dizzy = (q.dizzy - dt / 1.6).max(0.);
        }

        // Work on the ground plane, where up the screen means further away.
        let rel = |p: Pt| Pt((mouse.0 - p.0) / k, (mouse.1 - p.1) / (k * depth));
        let d = rel(self.pos);
        let dist = d.len();
        let dir = d.unit();
        let mut goal = self.pos;

        // Stroking a calm pet makes it purr instead of stepping aside.
        let rise = (self.pos.1 - mouse.1) / k;
        let over =
            !precision && ((mouse.0 - self.pos.0) / k).abs() < 27. && (4. ..86.).contains(&rise);
        let gentle = shift.len() < 900. * dt;
        if over
            && gentle
            && q.tumble <= 0.
            && (self.linger > 0. || self.speed < 60.)
            && self.quiet < 1.2
        {
            self.linger += dt;
            self.stroked += shift.len() / k;
        } else {
            self.linger = 0.;
            self.stroked = 0.;
        }
        let petting = self.linger > 0.;
        let stroked = self.stroked > 45. && self.linger > 0.5;
        let love = (stroked || self.purr > 0.) as u8 as f32;
        q.love += (love - q.love) * (1. - (-dt * if love > 0. { 7. } else { 3. }).exp());
        // Dogs roll over for it.
        let belly = (dog && self.purr > 0.25 && q.tumble <= 0.) as u8 as f32;
        q.belly += (belly - q.belly) * (1. - (-dt * if belly > 0. { 9. } else { 8. }).exp());
        if q.belly < 0.004 {
            q.belly = 0.;
        }

        // Someone who types gets company, but no show.
        self.typed = if self.typing && self.rules.types {
            self.typed + dt
        } else {
            0.
        };
        let awake = self.act.doze < 0.9 || (self.typed > 1.2 && self.nap < DEEP);
        let watching = self.typed > 0. && awake;
        if watching {
            self.quiet = self.quiet.min(START + 0.6);
            self.antic = Antic::None;
        }
        let q = &mut self.act;
        q.typing += (watching as u8 as f32 - q.typing) * (1. - (-dt * 5.).exp());
        let curious = (self.link && self.quiet < 4.) as u8 as f32;
        q.curious += (curious - q.curious) * (1. - (-dt * 9.).exp());

        // Pick a new idle trick each time the pointer comes to rest.
        if self.quiet < START || !self.rules.tricks || watching {
            self.antic = Antic::None;
        } else if self.antic == Antic::None {
            let near = self.toy && !precision && dist < 75.;
            self.antic = if near {
                games(self.pet)[self.round % GAMES.len()]
            } else {
                QUIET[self.round % QUIET.len()]
            };
            self.round += 1;
        }
        let slot = self.antic.length();
        let at = self.quiet - START;
        let playing = slot > 0. && at < slot;
        q.antic = if playing { self.antic } else { Antic::None };
        q.at = at.max(0.);
        let leap = q.antic == Antic::Pounce && (0.8..1.45).contains(&at);
        let nudge = if q.antic == Antic::Push {
            // The toy rolls away and then back to the click point.
            NUDGES
                .iter()
                .map(|t| smooth((at - t) / 0.13) * (1. - smooth((at - t - 0.24) / 0.55)))
                .sum()
        } else {
            0.
        };
        let nudge = Pt(dir.0, dir.1 * depth) * (10. * nudge);
        self.push = if moved || !playing {
            self.push * (-dt * 35.).exp()
        } else {
            nudge
        };

        if dist > 160. {
            // The pointer left, so there is no time for a happy circle.
            self.purr = 0.;
        }
        // Nothing here shows a pet that gets anywhere, so it stays in place.
        // That is falling over, circling and standing on the hind legs. A dog
        // also has to be up again after a belly rub, and done shaking itself
        // off after a dizzy spell.
        let upside = dog && q.belly > 0.05;
        let shakes = dog && q.dizzy > 0.1;
        let rooted = q.tumble > 0. || self.purr > 0. || upside || shakes || (q.both && q.tap < TAP);
        if rooted {
            // The chase goes on once it is back on its feet.
        } else if self.dragging {
            // Dogs carry it in the mouth, which is further ahead than the paws.
            goal = mouse - Pt(dir.0 * k, dir.1 * k * depth) * if dog { 40. } else { 27. };
        } else if leap {
            goal = mouse - Pt(dir.0 * k, dir.1 * k * depth) * 24.;
        } else if petting || playing {
            // Stay for the attention, or to finish the trick.
        } else if dist > gap {
            goal = mouse - Pt(dir.0 * k, dir.1 * k * depth) * gap;
        } else if dist < gap * 0.6 && self.quiet > 0.3 {
            let away = if dist < 4. {
                Pt(-q.yaw.sin(), -q.yaw.cos()) * -1.
            } else {
                dir
            };
            goal = mouse - Pt(away.0 * k, away.1 * k * depth) * (gap * 0.72);
        }
        let (mx, top) = (
            (size * 0.42).min(screen.0 * 0.5),
            (size * 1.02).min(screen.1 * 0.5),
        );
        goal.1 = goal.1.clamp(top, (screen.1 - size * 0.14).max(top));
        if precision {
            // Never stand on the text that is being pointed at.
            let (dx, rise) = ((mouse.0 - goal.0) / k, (goal.1 - mouse.1) / k);
            if dx.abs() < 46. && (-12. ..104.).contains(&rise) {
                let mut side = if dx.abs() < 2. {
                    if d.0 < 0. {
                        -1.
                    } else {
                        1.
                    }
                } else {
                    dx.signum()
                };
                if !(mx..=screen.0 - mx).contains(&(mouse.0 - side * 46. * k)) {
                    side = -side;
                }
                goal.0 = mouse.0 - side * 46. * k;
            }
        }
        goal.0 = goal.0.clamp(mx, screen.0 - mx);
        if let Some(ledge) = self.ledge.filter(|v| {
            // Rather sit on top of the taskbar than halfway in front of it.
            let resting = self.quiet > 0.6 && !precision && !playing && !petting && !rooted;
            resting && mouse.1 < *v && (goal.1 - v).abs() < 34. * k
        }) {
            goal.1 = ledge.max(top);
        }
        // It has to stand up before it can leave.
        let far = (goal - self.pos).len() > 8. * k;
        if far && q.sit.max(q.lie) > 0.5 {
            self.quiet = self.quiet.min(0.2);
        }
        let free = 1. - smooth((q.sit.max(q.lie) - 0.1) / 0.5);
        // Ease toward the goal, but never faster than the pet can run.
        if rooted || free < 0.5 {
            self.rush = RUSH;
        } else if dist < gap * 1.5 {
            self.rush = f32::MAX;
        } else {
            self.rush = (self.rush * (1. + 4.5 * dt)).min(f32::MAX);
        }
        let top = match self.top {
            Some(v) if leap => v.max(700.),
            // Pushing goes a little faster so the pet can keep its paws on.
            Some(v) if self.dragging => v * 1.5,
            Some(v) => v,
            None => self.rush,
        };
        let from = self.pos;
        // A dragged load keeps the paws glued to it.
        let (snap, grip) = if self.dragging {
            (30., 70.)
        } else {
            (12., 32.)
        };
        let parts = (dt / 0.01).ceil();
        let part = dt / parts;
        for _ in 0..parts as usize {
            let pull = (goal - self.pos) * snap;
            let pull = pull * (top / pull.len().max(0.001)).min(1.) * free;
            self.vel = self.vel + (pull - self.vel) * (1. - (-part * grip).exp());
            self.pos = self.pos + self.vel * part;
        }
        let step = self.pos - from;
        let v = Pt(step.0 / k, step.1 / (k * depth)).len() / dt;
        self.speed += (v - self.speed) * (1. - (-dt * 16.).exp());
        // Digging in the heels, once, where a real sprint ends. A pet that
        // keeps up with the pointer has nothing to brake for.
        let near = (goal - self.pos).len() < 70.;
        self.skid = (self.skid - dt).max(0.);
        if self.top.is_none() || rooted || self.dragging || leap {
            (self.sprint, self.skid) = (0., 0.);
        } else if near {
            if self.sprint > 0.45 && self.quiet > 0.03 {
                self.skid = 0.22;
            }
            self.sprint = 0.;
        } else {
            self.skid = 0.;
            if self.vel.len() > top * 0.9 {
                self.sprint += dt;
            }
        }
        let brake = (self.skid > 0.) as u8 as f32;
        let pushing = (self.dragging && dist < gap * 1.6 && !rooted) as u8 as f32;
        q.drag += (pushing - q.drag) * (1. - (-dt * 13.).exp());
        q.brake += (brake - q.brake) * (1. - (-dt * if brake > 0. { 26. } else { 9. }).exp());
        let v = if leap { 0. } else { self.speed };

        // A slow hand is uneven, so the gait does not change back at once.
        // Only a real sprint or a stop does that.
        self.pace += (v - self.pace) * (1. - (-dt * 4.).exp());
        self.galloping = if self.galloping {
            v > 45. && self.pace.max(v * 0.5) > 85.
        } else {
            v > 260. || (v > 150. && self.pace > 150.)
        };
        let run = self.galloping as u8 as f32;
        let walk = smooth((v - 7.) / 18.) * (1. - run);
        let gait = 1. - (-dt * 15.).exp();
        q.run += (run - q.run) * gait;
        q.walk += (walk - q.walk) * gait;
        if v < 4. {
            q.run *= 1. - gait;
            q.walk *= 1. - gait;
        }
        // Gait cycles per second. The reel gallops at three to five.
        let beat = if q.run > q.walk {
            2.7 + 2. * (v / 900.).min(1.)
        } else {
            (v / 30.).clamp(1.3, 2.9)
        };
        if q.run + q.walk > 0.02 {
            q.phase += dt * beat * TAU;
        }

        let d = rel(self.pos - self.push);
        q.ball = (d.0, d.1);
        let travels = dist > gap * 1.6 && !playing && !rooted;
        if v > 12. && (self.quiet < START || travels) {
            // Someone on the way is not at rest, however long the pointer is.
            self.quiet = self.quiet.min(0.2);
        }
        // A game is an interlude. The usual routine waits until it is over.
        let rest = if playing {
            START
        } else {
            self.quiet - if at > 0. { slot } else { 0. }
        };
        let mut want = if d.len() > 7. { d.0.atan2(d.1) } else { q.yaw };
        if rest > 0.75 && want.abs() > 0.7 {
            // Settle three quarters toward the viewer.
            want = want.signum() * 0.62;
        }
        if q.meow > 0. && v < 30. && want.abs() > 1. {
            // Say it to someone.
            want = want.signum();
        }
        if q.tumble > 0. {
            // Show the belly side on.
            want = if q.yaw < 0. { -1.25 } else { 1.25 };
            if dog {
                // It lands on its bottom and looks at you.
                want *= 0.4;
            }
        }
        self.sideways = (self.sideways - dt).max(0.);
        // Only in place. On the run, it faces where it goes.
        let aside = self.sideways > 0. && q.tumble <= 0. && v < 60.;
        if aside {
            want = 1.4 * q.yaw.signum();
        }
        if upside {
            want = 1.1 * q.yaw.signum();
        }
        if q.curl <= 0. {
            // Whatever it starts, it finishes.
            q.aside = aside;
        }
        // Turning around takes a moment.
        q.way += (self.way - q.way) * (1. - (-dt * 14.).exp());
        if self.purr > 0. && q.tumble <= 0. && !self.rules.still && !dog {
            // Purring pets turn in a happy little circle.
            q.yaw = wrap(q.yaw + dt * TAU / 2.4);
        } else {
            q.yaw = wrap(
                q.yaw
                    + wrap(want - q.yaw) * (1. - (-dt * if rest > 0.75 { 7. } else { 14. }).exp()),
            );
        }

        // Curl up while the page moves. One notch is enough for a whole turn,
        // and more scrolling turns it faster.
        self.rolled += dt;
        self.nudge = (self.nudge - dt * 20.).max(0.);
        let moving = self.rolled < 0.32;
        let curl = (q.tumble <= 0. && (moving || q.curl > 0.5 && q.spin != 0.)) as u8 as f32;
        if curl > 0. {
            if moving {
                // On the move, the ball rolls over the ground.
                self.scroll = (self.scroll + v * dt / 17.).clamp(-9., 9.);
            }
            let least = if moving { 9. } else { 13. } * dt;
            let owed = self.scroll * (1. - (-dt * 14.).exp());
            let turn = (owed * self.way).clamp(least, if dog { 17. } else { 26. } * dt) * self.way;
            self.scroll -= turn.abs().min(self.scroll.abs()) * self.scroll.signum();
            let from = q.spin;
            q.spin = wrap(from + turn);
            // Once the page rests, the turn ends on the feet.
            if !moving && self.scroll.abs() < 0.5 && from * self.way < 0. && q.spin * self.way >= 0.
            {
                q.spin = 0.;
            }
        } else {
            self.scroll = 0.;
            q.spin *= (-dt * 13.).exp();
        }
        q.curl += (curl - q.curl) * (1. - (-dt * if curl > 0. { 20. } else { 9. }).exp());
        if q.curl < 0.004 {
            (q.curl, q.spin) = (0., 0.);
        }
        q.meow = (q.meow - dt).max(0.);
        q.load += (self.load as u8 as f32 - q.load) * (1. - (-dt * 8.).exp());

        // Idle beats in the order of the reel. Sit, wash, grow drowsy with
        // heavy eyelids, yawn, sink down slowly, nap.
        let busy = petting
            || upside
            || shakes
            || self.purr > 0.
            || curl > 0.
            || q.meow > 0.
            || self.dragging
            || self.load
            || q.hold
            || q.tap < 0.6
            || q.tumble > 0.
            || q.startle < 0.3;
        if busy && !petting {
            // The routine starts over afterwards, not somewhere in the middle.
            self.quiet = self.quiet.min(START - 0.01);
        }
        let on = |from: f32, to: f32| ((from..to).contains(&rest) && !busy) as u8 as f32;
        let ease = |v: &mut f32, to: f32, up: f32| {
            let rate = if to > *v { up } else { 16. };
            *v += (to - *v) * (1. - (-dt * rate).exp());
            if (*v - to).abs() < 0.004 {
                *v = to;
            }
        };
        let wait = self.load && !far && self.speed < 20. && !self.dragging;
        ease(&mut q.sit, on(1.0, 1e9).max(wait as u8 as f32), 9.);
        let itch = self.antic == Antic::Scratch;
        let tidy = self.rules.tricks as u8 as f32;
        ease(&mut q.wash, on(1.45, 2.9) * tidy * !itch as u8 as f32, 11.);
        ease(&mut q.scratch, on(1.4, 2.9) * itch as u8 as f32, 9.);
        ease(&mut q.yawn, on(3.2, 3.75), 9.);
        ease(&mut q.lie, on(3.9, 1e9), 3.2);
        ease(&mut q.doze, on(3.1, 1e9) * 0.5 + on(4.3, 1e9) * 0.5, 3.);
        // Dogs turn around once before they lie down.
        q.settle = if busy {
            0.
        } else {
            ((rest - 3.15) / 0.95).clamp(0., 1.)
        };
        self.nap = if self.asleep() { self.nap + dt } else { 0. };
        self.act.hush = smooth(self.nap + 2. - DEEP);
        if dog {
            // The swing goes on from wherever it is, whatever the mood. A happy
            // tail swings wider and only a little faster.
            let (swing, joy) = &mut self.act.wag;
            *swing = (*swing + dt * (4.8 + 4. * *joy)).rem_euclid(std::f32::consts::TAU);
            let (now, to) = (*joy, crate::dog::joy(&self.act));
            self.act.wag.1 = now + (to - now) * (1. - (-dt * 6.).exp());
        }
        let tug = (dog && self.act.hold && self.act.tap > 0.3) as u8 as f32;
        self.act.tug += (tug - self.act.tug) * (1. - (-dt * 11.).exp());
        self.trail(dt, k);
        self.ease_over(dt, &before);
    }
    /// A trick that is cut short, a button that is let go or a click in the
    /// middle of another one would make the pet jump into its next pose. It
    /// gets there from wherever it was instead.
    fn ease_over(&mut self, dt: f32, before: &Act) {
        let a = &mut self.act;
        let cut = a.antic != before.antic
            || a.tap < before.tap
            || a.hold != before.hold
            || a.meow > before.meow
            || a.startle < before.startle
            || (a.settle - before.settle).abs() > 1.5 * dt;
        let pose = figure::plain(self.pet, a);
        match self.shown {
            Some((pet, last)) if pet == self.pet && cut => {
                a.slip = last.plus(pose, -1.);
                // Whole turns make no difference.
                a.slip.twist = wrap(a.slip.twist);
                a.slip.roll = wrap(a.slip.roll);
            }
            Some((pet, _)) if pet == self.pet => {
                // Up to half a turn takes longer than a paw.
                let twist = a.slip.twist * (-dt * 12.).exp();
                a.slip = Key::default().plus(a.slip, (-dt * 20.).exp());
                a.slip.twist = twist;
            }
            _ => a.slip = Key::default(),
        }
        self.shown = Some((self.pet, pose.plus(a.slip, 1.)));
    }
    /// Hats, bows and bells lag behind the body on small springs.
    fn trail(&mut self, dt: f32, k: f32) {
        let q = &mut self.act;
        let kick = (self.vel - self.last_vel) * (1. / k);
        self.last_vel = self.vel;
        let (s, c) = q.yaw.sin_cos();
        let ahead = kick.0 * s + kick.1 * c * 2.;
        let aside = kick.0 * c - kick.1 * s * 2.;
        let spun = wrap(q.yaw - self.last_yaw) + if q.tumble > 0.66 { dt * 9. } else { 0. };
        self.last_yaw = q.yaw;
        let (x, z, y) = &mut self.wobble;
        *x -= ahead * 0.0105;
        *z += aside * 0.0105 + spun * 1.1;
        let started = |t: f32| t < dt * 1.01;
        if started(q.startle) {
            (*x, *y) = (*x - 2.4, *y + 52.);
        }
        if started((q.tap - 0.15).abs()) {
            (*x, *y) = (*x + 2.2, *y + 18.);
        }
        if q.antic == Antic::Pounce && started((q.at - 1.02).abs()) {
            (*x, *y) = (*x + 4., *y + 60.);
        }
        if q.dizzy > 0. && q.tumble == 0. {
            *z += (q.t * 7.).cos() * q.dizzy * dt * 9.;
        }
        // Small steps keep the springs stable at any frame rate.
        let parts = (dt / 0.004).ceil();
        let part = dt / parts;
        for _ in 0..parts as usize {
            for (v, at, w, most) in [
                (&mut self.wobble.0, &mut q.sway.0, 17., 0.55),
                (&mut self.wobble.1, &mut q.sway.1, 17., 0.55),
                (&mut self.wobble.2, &mut q.sway.2, 24., 6.),
            ] {
                *v += (-w * w * *at - 0.42 * w * *v) * part;
                *at = (*at + *v * part).clamp(-most, most);
            }
        }
        let still = |v: f32, at: f32| v.abs() < 0.01 && at.abs() < 0.001;
        let ((a, b, c), (d, e, f)) = (self.wobble, q.sway);
        if still(a, d) && still(b, e) && still(c, f) {
            (self.wobble, q.sway) = ((0., 0., 0.), (0., 0., 0.));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCREEN: Pt = Pt(1000., 800.);
    fn hold(c: &mut Chase, m: Pt, n: usize) {
        for _ in 0..n {
            c.step(1. / 60., m, SCREEN, 72., false, false);
        }
    }
    #[test]
    fn preferences_are_bounded() {
        assert!(Settings::parse("0 12 0 1 72").is_none());
        assert!(Settings::parse("0 0 8 1 72").is_none());
        assert_eq!(
            Settings::parse("0 3 1 0 250").unwrap(),
            Settings {
                hat: 3,
                toy: 1,
                collar: 0,
                size: Settings::MAX,
                pet: 0,
                ..Settings::default()
            }
        );
        // The choice for the X was added later and may be missing.
        assert!(!Settings::parse("0 3 1 0 72").unwrap().quit);
        assert!(Settings::parse("0 3 1 0 72 1").unwrap().quit);
        let old = Settings::parse("0 3 1 0 72 1").unwrap();
        assert!(old.chase && !old.asked);
        // The slider of an earlier version, with and without a limit.
        assert!(Settings::parse("0 3 1 0 72 0 9 1").unwrap().chase);
        let new = Settings::parse("0 3 1 0 72 0 18 1").unwrap();
        assert!(new.top().is_none() && new.asked);
        assert_eq!(Settings::default().collar, 1);
        // Switches and the theme came last. Files without them get the usual.
        assert_eq!(new.on, Settings::default().on);
        assert!(!new.on[LEAVES] && new.on[TRICKS]);
        let all = Settings::parse("7 11 7 5 72 0 5 1 33 2").unwrap();
        assert_eq!(all.on, std::array::from_fn(|i| i == TRICKS));
        // Every switch keeps its place in the file.
        let some = Settings::parse("0 0 0 1 72 0 5 1 97 0").unwrap();
        assert!(some.on[LEAVES] && !some.on[HOTKEY] && !some.on[TYPES]);
        let some = Settings::parse("0 0 0 1 72 0 5 1 128 0").unwrap();
        assert!(some.on[HOTKEY] && !some.on[LEAVES]);
        assert_eq!((all.pet, all.hat, all.toy, all.theme), (7, 11, 7, 2));
        assert_eq!(Settings::parse("0 0 0 1 72 0 5 1 33 9").unwrap().theme, 0);
        assert!(Settings::parse("0 0 0 7 72").is_none());
        // Every pet is in exactly one group.
        let mut all: Vec<_> = KINDS.iter().flat_map(|k| k.1).copied().collect();
        all.sort();
        assert!(all.into_iter().eq(0..PETS.len()));
        assert!((0..PETS.len()).all(|p| dog(p) == (kind(p) == 1)));
    }
    #[test]
    fn it_faces_and_trails_the_pointer() {
        let mut c = Chase::default();
        for x in 200..700 {
            c.step(
                1. / 60.,
                Pt(x as f32 * 1.2, 400.),
                SCREEN,
                72.,
                false,
                false,
            );
        }
        assert!(c.pos.0 < 839. - 30.);
        assert!((c.act.yaw - PI / 2.).abs() < 0.3 && c.act.run + c.act.walk > 0.6);
        for x in (200..700).rev() {
            c.step(
                1. / 60.,
                Pt(x as f32 * 1.2, 400.),
                SCREEN,
                72.,
                false,
                false,
            );
        }
        assert!((c.act.yaw + PI / 2.).abs() < 0.3);
        for y in (100..400).rev() {
            c.step(1. / 60., Pt(240., y as f32), SCREEN, 72., false, false);
        }
        assert!(c.act.yaw.abs() > 2.6, "moving up shows its back");
    }
    #[test]
    fn it_sits_washes_naps_and_wakes() {
        let mut c = Chase::default();
        let m = Pt(300., 300.);
        hold(&mut c, m, 90);
        assert!(c.act.sit > 0.7 && c.act.lie == 0.);
        hold(&mut c, m, 45);
        assert!(c.act.wash > 0.8);
        hold(&mut c, m, 80);
        assert!(
            c.act.lie == 0. && (0.3..0.6).contains(&c.act.doze),
            "drowsy first"
        );
        hold(&mut c, m, 40);
        assert!(
            (0.2..0.9).contains(&c.act.lie) && !c.asleep(),
            "sinks down slowly"
        );
        hold(&mut c, m, 110);
        assert!(c.asleep());
        assert!(c.act.lie > 0.95 && c.act.doze > 0.9 && c.act.wash < 0.01);
        c.step(1. / 60., m, SCREEN, 72., true, false);
        hold(&mut c, m, 14);
        assert!(c.act.tap < 0.3 && c.act.doze < 0.1);
        hold(&mut c, Pt(700., 300.), 8);
        assert!(c.act.run > 0.5);
    }
    #[test]
    fn deep_sleep_ends_at_once() {
        for wake in 0..4 {
            let mut c = Chase::default();
            let m = Pt(300., 300.);
            hold(&mut c, m, 1200);
            assert!(c.asleep() && !c.deep() && c.act.hush == 0.);
            hold(&mut c, m, 2000);
            assert!(c.deep() && c.act.hush == 1.);
            match wake {
                0 => hold(&mut c, Pt(320., 300.), 1),
                1 => c.step(1. / 60., m, SCREEN, 72., true, false),
                2 => c.scroll(0., 5.),
                _ => c.meow(0),
            }
            assert!(!c.deep());
            hold(&mut c, m, 6);
            assert!(!c.asleep() && c.act.hush == 0.);
        }
    }
    #[test]
    fn it_has_to_catch_up() {
        for rate in [60., 144.] {
            let mut c = Chase {
                top: Some(700.),
                ..Chase::default()
            };
            hold(&mut c, Pt(60., 400.), 60);
            let (mut last, mut t) = (c.pos, 0.);
            while (c.pos.0 - 950.).abs() > 60. {
                c.step(1. / rate, Pt(950., 400.), SCREEN, 72., false, false);
                assert!((c.pos - last).len() * rate <= 701.);
                last = c.pos;
                t += 1. / rate;
                if t > 0.3 && c.pos.0 < 700. {
                    assert!(c.act.run > 0.9 && c.act.sit == 0.);
                }
            }
            assert!((1.0..1.6).contains(&t), "{t}");
        }
    }
    /// Whole pixels, uneven and with short stops, like a real slow hand.
    #[test]
    fn a_slow_hand_looks_calm() {
        for top in [Some(700.), None] {
            for speed in [40., 90., 150., 220., 320.] {
                let mut c = Chase {
                    top,
                    ..Chase::default()
                };
                let (mut x, mut t) = (100f32, 0f32);
                let (mut turns, mut last, mut way) = (0, 0f32, 0f32);
                for i in 0..480 {
                    t += 1. / 120.;
                    x += speed * (1. + 0.75 * (t * 13.).sin() * (t * 3.1).cos()) / 120.;
                    c.step(
                        1. / 120.,
                        Pt(x.round(), 400.),
                        Pt(3000., 800.),
                        72.,
                        false,
                        false,
                    );
                    assert_eq!(c.act.brake, 0.);
                    let d = c.act.run - last;
                    if d.abs() > 0.004 {
                        turns += (d * way < 0. && i > 60) as i32;
                        (way, last) = (d, c.act.run);
                    }
                }
                assert!(turns < 3, "{speed} {turns}");
            }
        }
    }
    #[test]
    fn it_brakes_once_after_a_sprint() {
        for (top, wanted) in [(Some(700.), 1), (None, 0)] {
            let mut c = Chase {
                top,
                ..Chase::default()
            };
            hold(&mut c, Pt(60., 400.), 60);
            let (mut times, mut on) = (0, false);
            for _ in 0..200 {
                hold(&mut c, Pt(950., 400.), 1);
                times += (c.act.brake > 0.5 && !on) as i32;
                on = c.act.brake > 0.5;
            }
            assert_eq!(times, wanted);
        }
    }
    #[test]
    fn it_only_travels_on_its_feet() {
        for top in [Some(700.), None] {
            let new = || {
                let mut c = Chase {
                    top,
                    ..Chase::default()
                };
                hold(&mut c, Pt(400., 400.), 20);
                c
            };
            // Flat on its back, wherever the pointer goes.
            let mut c = new();
            for i in 0..40 {
                let x = 400. + if (i / 4) % 2 == 0 { 30. } else { -30. };
                hold(&mut c, Pt(x, 400.), 1);
            }
            hold(&mut c, Pt(950., 100.), 6);
            assert!(c.act.tumble > 0.5);
            let at = c.pos;
            while c.act.tumble > 0. {
                assert!((c.pos - at).len() < 3.);
                hold(&mut c, Pt(950., 100.), 1);
            }
            // Then it gets there without a jump.
            for _ in 0..150 {
                let from = c.pos;
                hold(&mut c, Pt(950., 100.), 1);
                let fast = (c.pos - from).len() * 60.;
                assert!(fast < 2600., "{fast} {:?}", c.act);
            }
            assert!((c.pos - Pt(950., 100.)).len() < 60.);
            // Out of a nap, it stands up first.
            let mut c = new();
            hold(&mut c, Pt(400., 400.), 400);
            assert!(c.asleep());
            let at = c.pos;
            while c.act.lie > 0.6 || c.act.sit > 0.6 {
                hold(&mut c, Pt(900., 400.), 1);
                assert!((c.pos - at).len() < 3.);
            }
            hold(&mut c, Pt(900., 400.), 90);
            assert!((c.pos - Pt(900., 400.)).len() < 60.);
            // Even when only the kind of pointer changes over a sleeping pet.
            let mut c = new();
            let m = c.pos - Pt(0., 30.);
            hold(&mut c, m, 500);
            for _ in 0..90 {
                c.step(1. / 60., m, SCREEN, 72., false, true);
            }
            assert!((c.pos.0 - m.0).abs() / 0.72 > 38.);
        }
    }
    #[test]
    fn it_follows_to_another_display_from_the_edge() {
        let mut c = Chase {
            top: Some(700.),
            ..Chase::default()
        };
        hold(&mut c, Pt(990., 400.), 60);
        let from = c.pos;
        // The next display starts where this one ends.
        c.cross();
        c.step(1. / 60., Pt(4., 402.), SCREEN, 72., false, false);
        assert!((c.pos.0 - (from.0 - 986.)).abs() < 14., "{:?}", c.pos);
        assert_eq!(c.act.tumble, 0.);
        hold(&mut c, Pt(300., 402.), 60);
        assert!((230. ..300.).contains(&c.pos.0));
    }
    #[test]
    fn games_take_turns_and_leave_the_toy_in_place() {
        let mut c = Chase {
            toy: true,
            ..Chase::default()
        };
        let mut seen = vec![];
        for i in 0..GAMES.len() {
            let m = Pt(300. + 60. * (i % 2) as f32, 400.);
            let (mut far, mut flat) = (0f32, 0f32);
            for f in 0..620 {
                c.step(1. / 60., m, SCREEN, 72., false, false);
                far = far.max(c.push().len());
                flat = flat.max(c.squash());
                if f == 60 {
                    seen.push(c.antic);
                }
            }
            assert_eq!(far > 5., c.antic == Antic::Push);
            assert_eq!(flat > 0.9, c.antic == Antic::Pounce);
            assert!(far < 12. && c.push().len() < 0.01 && c.asleep());
        }
        assert_eq!(seen, GAMES);
        // Without a toy, or over text, there is nothing to push around.
        let mut c = Chase {
            toy: true,
            ..Chase::default()
        };
        for _ in 0..400 {
            c.step(1. / 60., Pt(500., 400.), SCREEN, 72., false, true);
            assert_eq!(c.push().len(), 0.);
        }
    }
    #[test]
    fn it_reacts_to_what_the_mouse_does() {
        let new = || {
            let mut c = Chase {
                top: Some(700.),
                toy: true,
                ..Chase::default()
            };
            hold(&mut c, Pt(400., 400.), 40);
            c
        };
        // Dragging keeps it close behind with both paws on the load.
        let mut c = new();
        for i in 0..60 {
            c.step(
                1. / 60.,
                Pt(400. + 7. * i as f32, 400.),
                SCREEN,
                72.,
                true,
                false,
            );
        }
        assert!(c.act.drag > 0.9 && c.act.ball.0.hypot(c.act.ball.1) < 45. && !c.act.hold);
        hold(&mut c, Pt(813., 400.), 30);
        assert!(c.act.drag < 0.02);
        // Buttons pick the paw.
        for (b, left, both) in [(1, true, false), (2, false, false), (4, false, true)] {
            let mut c = new();
            c.buttons = b;
            c.step(1. / 60., Pt(400., 400.), SCREEN, 72., true, false);
            assert!((c.act.left, c.act.both, c.act.tap) == (left, both, 0.));
        }
        // Scrolling rolls it up and it always lands on its feet.
        let mut c = new();
        for _ in 0..30 {
            c.scroll(0., 20.);
            hold(&mut c, Pt(400., 400.), 1);
        }
        assert!(c.act.curl > 0.9 && c.act.spin != 0.);
        hold(&mut c, Pt(400., 400.), 90);
        assert!(c.act.curl == 0. && c.act.spin == 0.);
        // One notch of a wheel is a whole turn either way, a hard scroll is
        // several, and a finger that only rests on the pad is none.
        let turned = |step: f32, times: usize| {
            let (mut c, mut all) = (new(), 0.);
            for i in 0..150 {
                if i < times {
                    c.scroll(0., step);
                }
                let from = c.act.spin;
                hold(&mut c, Pt(400., 400.), 1);
                all += wrap(c.act.spin - from);
            }
            assert!(c.act.curl == 0. && c.act.spin == 0.);
            all / TAU
        };
        assert!((turned(12., 1) - 1.).abs() < 0.05, "{}", turned(12., 1));
        assert!((turned(-40., 1) + 1.).abs() < 0.05, "{}", turned(-40., 1));
        assert!(turned(12., 30) > 2.5, "{}", turned(12., 30));
        assert_eq!(turned(1., 2), 0.);
        c.meow(0);
        hold(&mut c, Pt(400., 400.), 10);
        assert!(c.act.meow > 1. && c.act.sit == 0.);
        // Waiting pets sit down and stay awake.
        c.load = true;
        hold(&mut c, Pt(400., 400.), 700);
        assert!(c.act.sit > 0.9 && c.act.load > 0.9 && c.act.lie == 0.);
        // A slow wiggle is a tickle and not a tumble.
        let mut c = new();
        for i in 0..150 {
            let x = 400. + 25. * (i as f32 / 60. * TAU * 2.5).sin();
            c.step(1. / 60., Pt(x, 400.), SCREEN, 72., false, false);
            assert_eq!(c.act.tumble, 0.);
        }
        assert!(c.act.love > 0.9);
    }
    #[test]
    fn quick_clicks_take_turns() {
        let mut c = Chase::default();
        let m = Pt(400., 400.);
        hold(&mut c, m, 60);
        let click = |c: &mut Chase| {
            c.buttons = 1;
            c.step(1. / 60., m, SCREEN, 72., true, false);
            c.buttons = 0;
            hold(c, m, 9);
        };
        click(&mut c);
        assert!(c.act.left && c.act.past > 1.);
        click(&mut c);
        // The left paw is still on its way back.
        assert!(!c.act.left && c.act.past > c.act.tap && c.act.past < TAP);
        click(&mut c);
        assert!(c.act.left);
        // After a break the button picks the paw again.
        hold(&mut c, m, 60);
        click(&mut c);
        assert!(c.act.left && c.act.past > 1.);
    }
    #[test]
    fn everything_wakes_it_with_a_hop() {
        let m = Pt(300., 300.);
        for wake in 0..4 {
            let mut c = Chase::default();
            hold(&mut c, m, 600);
            assert!(c.asleep());
            match wake {
                0 => c.step(1. / 60., Pt(310., 300.), SCREEN, 72., false, false),
                1 => c.step(1. / 60., m, SCREEN, 72., true, false),
                2 => c.scroll(0., 5.),
                _ => c.meow(2),
            }
            assert!(c.act.startle < 0.05, "{wake}");
        }
    }
    #[test]
    fn typing_keeps_it_company() {
        let m = Pt(300., 300.);
        let mut c = Chase {
            typing: true,
            ..Chase::default()
        };
        hold(&mut c, m, 1200);
        assert!(c.act.sit > 0.95 && c.act.lie == 0. && c.act.typing > 0.9);
        // A pause to think is fine. Typing on wakes it gently.
        c.typing = false;
        hold(&mut c, m, 400);
        assert!(c.asleep());
        c.typing = true;
        hold(&mut c, m, 160);
        assert!(c.act.lie < 0.05 && c.act.sit > 0.9 && c.act.startle > 1.);
        c.rules.types = false;
        hold(&mut c, m, 600);
        assert!(c.asleep());
    }
    #[test]
    fn switches_and_reduced_motion() {
        let off = Settings {
            on: [false; HABITS.len()],
            ..Settings::default()
        };
        for rules in [
            Rules::new(off, false),
            Rules::new(Settings::default(), true),
        ] {
            let mut c = Chase {
                rules,
                toy: true,
                ..Chase::default()
            };
            for _ in 0..900 {
                hold(&mut c, Pt(400., 400.), 1);
                assert!(c.act.antic == Antic::None && c.act.wash == 0. && c.act.scratch == 0.);
            }
            assert!(c.asleep());
            c.scroll(0., 50.);
            hold(&mut c, Pt(400., 400.), 5);
            assert_eq!(c.act.curl, 0.);
            for i in 0..60 {
                let x = 400. + if (i / 4) % 2 == 0 { 30. } else { -30. };
                hold(&mut c, Pt(x, 400.), 1);
                assert_eq!(c.act.tumble, 0.);
            }
            c.meow(1);
            assert_eq!(c.act.meow > 0., rules.talks);
        }
    }
    #[test]
    fn dogs_answer_in_their_own_way() {
        let new = |pet: usize| {
            let mut c = Chase {
                pet,
                toy: true,
                top: Some(700.),
                ..Chase::default()
            };
            hold(&mut c, Pt(400., 400.), 40);
            c
        };
        for pet in [0, WHITE_HUSKY, WHITE_HUSKY + 1] {
            // Quick clicks make only a dog dig, which ends by itself.
            let mut c = new(pet);
            for i in 0..60 {
                let down = i % 12 < 4;
                c.step(1. / 60., Pt(400., 400.), SCREEN, 72., down, false);
            }
            assert!(c.act.dig > 0.8);
            hold(&mut c, Pt(400., 400.), 90);
            assert!(c.act.dig < 0.05);
            // A gentle shake is a belly rub for dogs and a circle for cats.
            let mut c = new(pet);
            let mut most = 0f32;
            for i in 0..150 {
                let x = 400. + 25. * (i as f32 / 60. * TAU * 2.5).sin();
                hold(&mut c, Pt(x, 400.), 1);
                most = most.max(c.act.belly);
            }
            assert_eq!(most > 0.9, dog(pet), "{most}");
            hold(&mut c, Pt(400., 400.), 240);
            assert!(c.act.belly == 0. && c.act.tumble == 0.);
            // One notch is one round after the tail, and it ends facing ahead.
            let (mut c, mut all) = (new(pet), 0.);
            c.scroll(0., 12.);
            for _ in 0..120 {
                let from = c.act.spin;
                hold(&mut c, Pt(400., 400.), 1);
                all += wrap(c.act.spin - from);
            }
            assert!((all / TAU - 1.).abs() < 0.05 && c.act.spin == 0., "{all}");
            // It turns around once before it naps.
            let mut c = new(pet);
            let mut seen = [false; 2];
            for _ in 0..900 {
                hold(&mut c, Pt(400., 400.), 1);
                seen[0] |= (0.3..0.7).contains(&c.act.settle);
                seen[1] |= c.act.settle == 1.;
            }
            assert!(seen == [true; 2] && c.asleep());
        }
    }
    #[test]
    fn hats_swing_and_settle() {
        let mut c = Chase {
            top: Some(700.),
            ..Chase::default()
        };
        hold(&mut c, Pt(60., 400.), 60);
        let mut most = 0f32;
        for _ in 0..90 {
            hold(&mut c, Pt(950., 400.), 1);
            most = most.max(c.act.sway.0.abs());
        }
        assert!((0.08..0.56).contains(&most), "{most}");
        hold(&mut c, Pt(950., 400.), 900);
        assert_eq!(c.act.sway, (0., 0., 0.));
    }
    #[test]
    fn sideways_scrolling_rolls_sideways() {
        let mut c = Chase::default();
        hold(&mut c, Pt(400., 400.), 40);
        for _ in 0..20 {
            c.scroll(20., 1.);
            hold(&mut c, Pt(400., 400.), 1);
        }
        assert!(c.act.curl > 0.8 && c.act.yaw.abs() > 1.1);
    }
    #[test]
    fn it_sits_on_the_taskbar() {
        let mut c = Chase {
            ledge: Some(760.),
            ..Chase::default()
        };
        hold(&mut c, Pt(400., 752.), 400);
        assert!((c.pos.1 - 760.).abs() < 1., "{:?}", c.pos);
    }
    #[test]
    fn stroking_makes_it_purr() {
        let mut c = Chase::default();
        hold(&mut c, Pt(400., 400.), 40);
        for i in 0..90 {
            let to = c.pos - Pt(8. * (i as f32 * 0.2).sin(), 30.);
            let from = c.prev.unwrap();
            let d = to - from;
            c.step(
                1. / 60.,
                from + d * (6. / d.len().max(6.)),
                SCREEN,
                72.,
                false,
                false,
            );
        }
        assert!(c.act.love > 0.8 && c.act.run < 0.1);
        hold(&mut c, Pt(700., 400.), 9);
        assert!(c.act.run > 0.5);
        hold(&mut c, Pt(700., 400.), 60);
        assert!(c.act.love < 0.1);
    }
    #[test]
    fn it_stays_on_screen() {
        let mut c = Chase::default();
        for m in [Pt(0., 0.), Pt(999., 799.), Pt(999., 0.), Pt(0., 799.)] {
            hold(&mut c, m, 200);
            assert!((29. ..971.).contains(&c.pos.0) && (72. ..=791.).contains(&c.pos.1));
        }
    }
    #[test]
    fn text_under_the_pointer_stays_clear() {
        for m in [Pt(500., 300.), Pt(500., 20.), Pt(30., 400.), Pt(980., 400.)] {
            let mut c = Chase::default();
            for from in [Pt(500., 700.), Pt(200., 100.)] {
                for _ in 0..60 {
                    c.step(1. / 60., from, SCREEN, 72., false, true);
                }
                for _ in 0..90 {
                    c.step(1. / 60., m, SCREEN, 72., false, true);
                }
                let (dx, up) = ((m.0 - c.pos.0).abs() / 0.72, (c.pos.1 - m.1) / 0.72);
                assert!(dx > 38. || !(-10. ..100.).contains(&up), "{m:?} {dx} {up}");
            }
        }
    }
    #[test]
    fn shaking_tumbles() {
        let mut c = Chase::default();
        hold(&mut c, Pt(400., 400.), 20);
        for i in 0..40 {
            let x = 400. + if (i / 4) % 2 == 0 { 30. } else { -30. };
            c.step(1. / 60., Pt(x, 400.), SCREEN, 72., false, false);
        }
        assert!(c.act.tumble > 0. && c.act.dizzy == 1.);
        hold(&mut c, Pt(400., 400.), 200);
        assert!(c.act.tumble == 0. && c.act.dizzy > 0.);
        hold(&mut c, Pt(400., 400.), 110);
        assert_eq!(c.act.dizzy, 0.);
    }
}
