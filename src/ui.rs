use crate::{
    draw::*,
    model::*,
    pet,
    toys::{self, Motion, Pose},
};
use tiny_skia::{Pixmap, PixmapPaint, Transform};

pub const W: f32 = 480.;
pub const H: f32 = 756.;
const EDGE: f32 = 22.;
const INNER: f32 = W - EDGE * 2.;

/// Everything is mixed from the rabbit sticker, warm brown, cream and ear pink.
struct Theme {
    paper: u32,
    card: u32,
    line: u32,
    brown: u32,
    cocoa: u32,
    muted: u32,
    blush: u32,
    rose: u32,
    sky: u32,
    rug: u32,
    ring: u32,
    /// A switch that is off.
    off: u32,
    /// Covers the panel while a question is open.
    veil: u32,
    dark: bool,
}
const LIGHT: Theme = Theme {
    paper: 0xfaf2e6,
    card: 0xfffcf6,
    line: 0xeadcc8,
    brown: 0xa57d56,
    cocoa: 0x5b4231,
    muted: 0x7f634c,
    blush: 0xf7dcd5,
    rose: 0xe3a39b,
    sky: 0xb9d6dc,
    rug: 0xcbe2e4,
    ring: 0x4f8d97,
    off: 0xd8c9b5,
    veil: 0xd8faf2e6,
    dark: false,
};
const DARK: Theme = Theme {
    paper: 0x2c2521,
    card: 0x3a312b,
    line: 0x54463c,
    brown: 0xd0a274,
    cocoa: 0xf7ecdc,
    muted: 0xc9b49f,
    blush: 0x5c423b,
    rose: 0xbd837b,
    sky: 0x4a666e,
    rug: 0x5a7880,
    ring: 0x8fd0da,
    off: 0x6d5c50,
    veil: 0xd82c2521,
    dark: true,
};
/// For everyone who asked the system for more contrast.
const BOLD: Theme = Theme {
    paper: 0xffffff,
    card: 0xffffff,
    line: 0x4a3a30,
    brown: 0x5a3414,
    cocoa: 0x000000,
    muted: 0x1f1712,
    blush: 0xffd6cc,
    rose: 0xa04a3f,
    sky: 0xb9d6dc,
    rug: 0xcbe2e4,
    ring: 0x0050c8,
    off: 0x7a6a5e,
    veil: 0xf0ffffff,
    dark: false,
};
const BOLD_DARK: Theme = Theme {
    paper: 0x010101,
    card: 0x010101,
    line: 0xe6e6e6,
    brown: 0xffd34d,
    cocoa: 0xffffff,
    muted: 0xf2f2f2,
    blush: 0x4d3900,
    rose: 0xffe9a8,
    sky: 0x16343b,
    rug: 0x24505a,
    ring: 0x6fd3ff,
    off: 0x8a8a8a,
    veil: 0xf0010101,
    dark: true,
};

/// What the system asks of every program.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wishes {
    pub still: bool,
    pub dark: bool,
    pub contrast: bool,
}
impl Wishes {
    fn theme(self, s: Settings) -> &'static Theme {
        let dark = s.theme == 2 || s.theme == 0 && self.dark;
        match (self.contrast, dark) {
            (false, false) => &LIGHT,
            (false, true) => &DARK,
            (true, false) => &BOLD,
            (true, true) => &BOLD_DARK,
        }
    }
}

pub const PAGES: [&str; 3] = ["Look", "Habits", "App"];
/// Answers to the search for a newer version.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum News {
    #[default]
    None,
    Asking,
    Current,
    Newer(u16, u16, u16),
    Failed,
}

/// What some desktops need from the user before the pet can do everything.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum Note {
    /// GNOME loads its extension only with a login.
    Login,
    /// Clicks and scrolling need a permission.
    Mice,
    /// The desktop tells nobody about the pointer.
    Blind,
}
/// A question on top of the panel: its title, two lines and two answers.
type Card = (&'static str, [&'static str; 2], [&'static str; 2]);
const WELCOME: Card = (
    "Nice to meet you!",
    [
        "Should your pet come out by itself",
        "whenever you start your computer?",
    ],
    ["Not now", "Yes, please"],
);
impl Note {
    fn card(self) -> Card {
        match self {
            Note::Login => (
                "One last step",
                [
                    "Your pet comes out once you have",
                    "logged out of GNOME and in again.",
                ],
                ["Later", "Log out"],
            ),
            Note::Mice => (
                "May it feel your mouse?",
                [
                    "Then it reacts to clicks and scrolling.",
                    "Linux asks for your password once.",
                ],
                ["Not now", "Yes, please"],
            ),
            Note::Blind => (
                "It cannot see your pointer",
                [
                    "This desktop keeps that to itself.",
                    "Your pet can still play in here.",
                ],
                ["Okay", "Learn more"],
            ),
        }
    }
}

#[derive(PartialEq, Eq, Clone, Copy, Debug, Default)]
pub enum Item {
    #[default]
    Blank,
    Drag,
    Pause,
    Close,
    Preview,
    Page(usize),
    Collar(usize),
    /// Cats, dogs or bunnies.
    Kind(usize),
    Pet(usize),
    Hat(usize),
    Toy(usize),
    Size,
    Moves(usize),
    Habit(usize),
    Closing(usize),
    Theme(usize),
    Startup,
    Update,
    /// Answers to the question on the first start.
    Yes,
    Later,
}
#[derive(Clone, Copy)]
struct Box2(f32, f32, f32, f32);
impl Box2 {
    fn contains(self, m: Pt) -> bool {
        m.0 >= self.0 && m.1 >= self.1 && m.0 < self.0 + self.2 && m.1 < self.1 + self.3
    }
    fn center(self) -> f32 {
        self.0 + self.2 * 0.5
    }
}
const SCENE: Box2 = Box2(22., 70., 436., 200.);
const CLOSE: Box2 = Box2(424., 18., 34., 34.);
const PAUSE: Box2 = Box2(314., 18., 102., 34.);
const SIZE: Box2 = Box2(126., 711., 266., 32.);
const CARD_BOX: Box2 = Box2(48., 330., 384., 236.);
const LATER: Box2 = Box2(72., 500., 160., 42.);
const YES: Box2 = Box2(248., 500., 160., 42.);
const UPDATE: Box2 = Box2(278., 596., 180., 36.);

fn cell(i: usize, num: usize, y: f32, h: f32) -> Box2 {
    let space = if num > 6 { 6. } else { 8. };
    let step = (INNER + space) / num as f32;
    Box2(EDGE + step * i as f32, y, step - space, h)
}
/// Buttons that share the right side of a row.
fn side(i: usize, num: usize, y: f32) -> Box2 {
    let step = 288. / num as f32;
    Box2(178. + step * i as f32, y, step - 8., 34.)
}
fn row(y: f32) -> Box2 {
    Box2(EDGE, y, INNER, 44.)
}
fn items(tab: usize, kind: usize, ask: bool) -> Vec<(Item, Box2)> {
    if ask {
        // While the question is open, only its answers and the X work.
        return vec![(Item::Later, LATER), (Item::Yes, YES), (Item::Close, CLOSE)];
    }
    controls(tab, kind)
}
/// Everything on a page, in the order of the Tab key. The X comes last, so
/// nobody closes the panel by accident.
fn controls(tab: usize, kind: usize) -> Vec<(Item, Box2)> {
    use Item::*;
    let mut v = vec![(Pause, PAUSE), (Preview, SCENE)];
    v.extend((0..PAGES.len()).map(|i| (Page(i), cell(i, PAGES.len(), 281., 34.))));
    match tab {
        0 => {
            v.extend(
                (0..KINDS.len()).map(|i| (Kind(i), Box2(128. + 70. * i as f32, 322., 64., 25.))),
            );
            // Small groups leave some room, so that all pictures match.
            let pets = KINDS[kind].1;
            v.extend(
                pets.iter()
                    .enumerate()
                    .map(|(n, i)| (Pet(*i), cell(n, pets.len().max(6), 351., 54.))),
            );
            v.extend(
                (0..HATS.len()).map(|i| (Hat(i), cell(i % 6, 6, 441. + 49. * (i / 6) as f32, 43.))),
            );
            v.extend((0..COLLARS.len()).map(|i| (Collar(i), cell(i, COLLARS.len(), 571., 44.))));
            v.extend(
                TOY_ORDER
                    .iter()
                    .enumerate()
                    .map(|(n, i)| (Toy(*i), cell(n, TOYS.len(), 651., 46.))),
            );
            v.push((Size, SIZE));
        }
        1 => {
            v.extend((0..MOVES.len()).map(|i| (Moves(i), side(i, MOVES.len(), 334.))));
            v.extend((0..HOTKEY).map(|i| (Habit(i), row(384. + 51. * i as f32))));
        }
        _ => {
            v.extend((0..THEMES.len()).map(|i| (Theme(i), side(i, THEMES.len(), 334.))));
            v.extend((0..CLOSING.len()).map(|i| (Closing(i), side(i, CLOSING.len(), 384.))));
            v.push((Startup, row(437.)));
            v.push((Habit(HOTKEY), row(490.)));
            v.push((Update, UPDATE));
        }
    }
    v.push((Close, CLOSE));
    v
}
pub fn hit(m: Pt, tab: usize, kind: usize, ask: bool) -> Item {
    items(tab, kind, ask)
        .into_iter()
        .find_map(|(item, b)| b.contains(m).then_some(item))
        .unwrap_or(if m.1 < 65. { Item::Drag } else { Item::Blank })
}

/// What a control is to someone who cannot see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Role {
    Button = 0,
    /// One choice out of a group.
    Radio = 1,
    Switch = 2,
    Slider = 3,
}
pub struct Part {
    pub item: Item,
    pub at: (f32, f32, f32, f32),
    pub role: Role,
    pub on: bool,
    pub label: String,
}
pub fn parts(ui: &Ui, s: Settings, pause: bool) -> Vec<Part> {
    items(ui.tab, ui.kind(s), ui.card(s).is_some())
        .into_iter()
        .map(|(item, b)| {
            let named = |kind: &str, name: &str| format!("{kind}, {name}");
            let (role, on, label) = match item {
                Item::Pause if pause => (Role::Button, false, "Resume".into()),
                Item::Pause => (Role::Button, false, "Pause".into()),
                Item::Close if s.quit => (Role::Button, false, "Quit".into()),
                Item::Close => (Role::Button, false, "Close".into()),
                Item::Preview => (
                    Role::Button,
                    false,
                    format!("Playground with {}. Press to play", PETS[s.pet]),
                ),
                Item::Page(i) => (Role::Radio, i == ui.tab, named("Page", PAGES[i])),
                Item::Collar(i) => (Role::Radio, i == s.collar, named("Collar", COLLARS[i])),
                Item::Kind(i) => (Role::Radio, i == ui.kind(s), named("Show", KINDS[i].0)),
                Item::Pet(i) => (Role::Radio, i == s.pet, named("Companion", PETS[i])),
                Item::Hat(i) => (Role::Radio, i == s.hat, named("Headwear", HATS[i])),
                Item::Toy(i) => (Role::Radio, i == s.toy, named("Cursor", TOYS[i])),
                Item::Size => (Role::Slider, false, "Pet size in pixels".into()),
                Item::Moves(i) => (
                    Role::Radio,
                    (i == 1) == s.chase,
                    named("Movement", MOVES[i]),
                ),
                Item::Habit(i) => (
                    Role::Switch,
                    s.on[i],
                    format!("{}. {}", HABITS[i].0, HABITS[i].1),
                ),
                Item::Closing(i) => (
                    Role::Radio,
                    (i == 1) == s.quit,
                    named("When closed", CLOSING[i]),
                ),
                Item::Theme(i) => (Role::Radio, i == s.theme, named("Colors", THEMES[i])),
                Item::Startup => (Role::Switch, ui.startup, STARTUP.into()),
                Item::Update => (
                    Role::Button,
                    false,
                    format!("{}. {}", ui.news.action(), ui.news.line()),
                ),
                Item::Yes | Item::Later if s.asked => {
                    let (title, about, answers) = ui.card(s).unwrap_or(WELCOME);
                    let answer = answers[(item == Item::Yes) as usize];
                    let label = format!("{answer}. {title}. {}", about.join(" "));
                    (Role::Button, false, label)
                }
                Item::Yes => (
                    Role::Button,
                    false,
                    "Yes, start my pet with the computer".into(),
                ),
                Item::Later => (
                    Role::Button,
                    false,
                    "Not now, do not start with the computer".into(),
                ),
                Item::Blank | Item::Drag => (Role::Button, false, String::new()),
            };
            Part {
                item,
                at: (b.0, b.1, b.2, b.3),
                role,
                on,
                label,
            }
        })
        .collect()
}
impl News {
    pub fn action(self) -> &'static str {
        match self {
            News::Newer(..) => "Get it",
            News::Asking => "Looking",
            _ => "Check for updates",
        }
    }
    pub fn line(self) -> String {
        match self {
            News::None => "Only looks when you ask it to".into(),
            News::Asking => "Asking GitHub".into(),
            News::Current => "This is the latest version".into(),
            News::Newer(a, b, c) => format!("Version {a}.{b}.{c} is out"),
            News::Failed => "Could not reach GitHub".into(),
        }
    }
}
const STARTUP: &str = if cfg!(windows) {
    "Start with Windows"
} else {
    "Start at login"
};

#[derive(Default)]
pub struct Ui {
    pub hover: Item,
    pub focus: Item,
    /// The page that is open.
    pub tab: usize,
    /// Another kind of pet to look at than the one that is out.
    pub kind: Option<usize>,
    pub news: News,
    pub wishes: Wishes,
    /// The size slider is being dragged.
    pub sliding: bool,
    /// Starts with the computer.
    pub startup: bool,
    pub note: Option<Note>,
    pub mouse: Pt,
    pub pressed: bool,
    pub tap: bool,
    pub dirty: bool,
    /// The pointer moved over the panel since the last playground frame.
    pub touched: bool,
    stale: bool,
    base: Option<Pixmap>,
    pet: Option<Pixmap>,
    nap: pet::Nap,
    toy: Option<((usize, Pose, f32), Pixmap)>,
    motion: Motion,
    #[cfg(any(not(target_os = "macos"), test))]
    page: Option<Pixmap>,
    #[cfg(any(not(target_os = "macos"), test))]
    drawn: [i32; 4],
    woke: f64,
    thumbs: Vec<(Item, Pixmap)>,
    demo: Chase,
    clock: f64,
    ball: Pt,
}

/// The pet entertains itself for two rounds while nobody is playing with
/// it, then naps until the pointer comes back.
fn wander(t: f32) -> (Pt, bool) {
    if t > 25.2 {
        return (Pt(300., 150.), false);
    }
    let stops = [
        (0.0, 300., 150.),
        (6.8, 300., 150.),
        (7.5, 96., 120.),
        (8.2, 190., 168.),
        (9.1, 372., 112.),
        (9.8, 250., 172.),
        (11.2, 250., 172.),
        (11.8, 130., 160.),
        (12.6, 300., 150.),
    ];
    let t = t % 12.6;
    let tap = [10.15, 10.55, 10.95]
        .iter()
        .any(|b| (*b..b + 0.08).contains(&t));
    for w in stops.windows(2) {
        let ((a, x, y), (b, u, v)) = (w[0], w[1]);
        if t < b {
            let f = smooth((t - a) / (b - a));
            return (Pt(x + (u - x) * f, y + (v - y) * f), tap);
        }
    }
    (Pt(300., 150.), false)
}

impl Ui {
    /// The question that is open. The one of the first start comes first.
    fn card(&self, s: Settings) -> Option<Card> {
        if s.asked {
            self.note.map(Note::card)
        } else {
            Some(WELCOME)
        }
    }
    pub fn asks(&self, s: Settings) -> bool {
        self.card(s).is_some()
    }
    /// The kind of pet on show.
    pub fn kind(&self, s: Settings) -> usize {
        self.kind.unwrap_or_else(|| kind(s.pet))
    }
    pub fn next(&mut self, backward: bool, s: Settings) {
        let buttons: Vec<_> = items(self.tab, self.kind(s), self.card(s).is_some())
            .into_iter()
            .map(|v| v.0)
            .collect();
        let n = buttons.len();
        let index = buttons.iter().position(|x| *x == self.focus);
        self.focus = buttons[if backward {
            (index.unwrap_or(0) + n - 1) % n
        } else {
            index.map_or(0, |i| (i + 1) % n)
        }];
        self.dirty = true;
    }
    /// Seconds between playground frames. Every refresh while someone plays.
    fn pace(&self) -> f32 {
        if self.asleep() {
            0.03
        } else if self.hover == Item::Preview {
            0.003
        } else {
            0.0125
        }
    }
    /// Everything here can be pressed, except for the play area.
    pub fn over_button(&self) -> bool {
        !matches!(self.hover, Item::Blank | Item::Drag | Item::Preview)
    }
    pub fn asleep(&self) -> bool {
        self.demo.asleep() && !self.touched
    }
    pub fn deep(&self) -> bool {
        self.demo.deep() && !self.touched
    }
    /// Draws everything that stays still. Empty when nothing changed.
    pub fn base(&mut self, s: Settings, pause: bool, scale: f32) -> Option<&Pixmap> {
        let w = (W * scale).round() as u32;
        let resized = self.base.as_ref().is_none_or(|p| p.width() != w);
        if resized {
            self.thumbs = thumbs(scale);
        }
        if !self.dirty && !resized {
            return None;
        }
        let mut base = Pixmap::new(w, (H * scale).round() as u32).unwrap();
        panel(&mut Canvas::new(&mut base, scale), s, pause, self);
        self.dirty = false;
        self.stale = true;
        self.base = Some(base);
        self.base.as_ref()
    }
    /// Advances the playground and draws its pet when a frame is due. The
    /// position is in panel pixels.
    pub fn play(
        &mut self,
        s: Settings,
        pause: bool,
        t: f64,
        scale: f32,
    ) -> Option<(&Pixmap, (i32, i32))> {
        let dt = (t - self.clock).min(1.) as f32;
        if !self.stale && (pause || dt < self.pace() || self.deep()) {
            return None;
        }
        self.clock = t;
        let touched = std::mem::take(&mut self.touched) || self.stale || self.pressed;
        let changed = std::mem::take(&mut self.stale);
        if touched || self.woke == 0. {
            self.woke = t;
        }
        // The slider previews its change in a range that fits the scene.
        let span = (Settings::MAX - Settings::MIN) as f32;
        let size = 92. + 34. * (s.size - Settings::MIN) as f32 / span;
        if !pause {
            let dt = dt.clamp(0.001, 0.1);
            let play = self.hover == Item::Preview;
            let (goal, tap) = if play {
                let m = self.mouse - Pt(SCENE.0, SCENE.1);
                (m, self.pressed || self.tap)
            } else if self.wishes.still {
                (Pt(300., 150.), false)
            } else {
                wander((t - self.woke) as f32)
            };
            // The keyboard and screen readers can play from anywhere.
            let tap = tap || self.tap;
            self.tap = false;
            // Glide between the pointer and the demo path without a jump.
            let far = (goal - self.ball).len();
            let most = if play { 5000. } else { 520. } * dt;
            let from = self.ball;
            self.ball = if self.ball.len() == 0. || far <= most {
                goal
            } else {
                self.ball + (goal - self.ball) * (most / far)
            };
            self.demo.top = s.top();
            self.demo.toy = s.toy != SYSTEM;
            self.demo.pet = s.pet;
            self.demo.rules = Rules::new(s, self.wishes.still);
            self.demo.buttons = (play && tap) as u8;
            let push = self.demo.push();
            self.demo
                .step(dt, self.ball, Pt(SCENE.2, SCENE.3), size, tap, false);
            let shift = if from.len() == 0. {
                Pt::default()
            } else {
                self.ball - from
            };
            let shift = shift + (self.demo.push() - push);
            self.motion.step(s.toy, dt, shift, self.demo.act.doze < 0.4);
        }
        let k = size * scale / 100.;
        let (pix, mid) = pet::sprite(&mut self.pet, k);
        let foot = (
            (SCENE.0 + self.demo.pos.0) * scale,
            (SCENE.1 + self.demo.pos.1) * scale,
        );
        let at = ((foot.0 - mid.0).floor(), (foot.1 - mid.1).floor());
        let foot = (foot.0 - at.0, foot.1 - at.1);
        if changed || !self.demo.asleep() {
            self.nap = None;
        }
        if self.demo.asleep() {
            pet::napping(pix, s, &self.demo.act, foot, k, &mut self.nap, t);
        } else {
            pet::pet(pix, s, &self.demo.act, foot, k);
        }
        Some((pix, (at.0 as i32, at.1 as i32)))
    }
    /// Where the toy is, and its picture if that changed.
    pub fn toy(&mut self, s: Settings, scale: f32) -> (Option<&Pixmap>, (i32, i32)) {
        const REACH: f32 = 24.;
        let look = (s.toy, self.motion.pose(s.toy, self.demo.squash()), scale);
        let ball = self.ball + self.demo.push();
        let at = |v: f32| ((v - REACH) * scale).round() as i32;
        let at = (at(SCENE.0 + ball.0), at(SCENE.1 + ball.1));
        if self.toy.as_ref().is_some_and(|v| v.0 == look) {
            return (None, at);
        }
        let dim = (REACH * 2. * scale).ceil() as u32;
        let mut pix = Pixmap::new(dim, dim).unwrap();
        let mut c = Canvas::new(&mut pix, scale);
        toys::sticker_toy(&mut c.at(REACH, REACH, 0.58), s.toy, look.1);
        self.toy = Some((look, pix));
        (self.toy.as_ref().map(|v| &v.1), at)
    }
    /// Flattens the panel into one picture for systems without layers.
    /// Returns the area that changed as left, top, right and bottom pixels.
    #[cfg(any(not(target_os = "macos"), test))]
    pub fn compose(
        &mut self,
        s: Settings,
        pause: bool,
        t: f64,
        scale: f32,
    ) -> Option<(&Pixmap, [i32; 4])> {
        let fresh = self.base(s, pause, scale).is_some();
        let at = self.play(s, pause, t, scale)?.1;
        let (_, ball) = self.toy(s, scale);
        let (base, pet, toy) = (
            self.base.as_ref()?,
            self.pet.as_ref()?,
            &self.toy.as_ref()?.1,
        );
        let (w, h) = (base.width() as i32, base.height() as i32);
        let area = |at: (i32, i32), p: &Pixmap| {
            [
                at.0.clamp(0, w),
                at.1.clamp(0, h),
                (at.0 + p.width() as i32).clamp(0, w),
                (at.1 + p.height() as i32).clamp(0, h),
            ]
        };
        let join = |a: [i32; 4], b: [i32; 4]| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        };
        let drawn = join(area(at, pet), area(ball, toy));
        let whole = fresh || self.page.is_none();
        let page = self.page.get_or_insert_with(|| base.clone());
        let mut dirty = join(drawn, self.drawn);
        if whole {
            dirty = [0, 0, w, h];
            if page.width() != base.width() {
                *page = base.clone();
            }
        }
        // Wipe the previous pictures, then place the new ones.
        for y in dirty[1]..dirty[3] {
            let row = ((y * w + dirty[0]) * 4) as usize..((y * w + dirty[2]) * 4) as usize;
            page.data_mut()[row.clone()].copy_from_slice(&base.data()[row]);
        }
        for (p, at) in [(pet, at), (toy, ball)] {
            page.draw_pixmap(
                at.0,
                at.1,
                p.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
        self.drawn = drawn;
        Some((page, dirty))
    }
}

/// Menu pictures come from the same parts the pet wears.
fn thumbs(scale: f32) -> Vec<(Item, Pixmap)> {
    let plain = Settings {
        collar: 0,
        ..Settings::default()
    };
    let pets = (1..KINDS.len()).flat_map(|i| {
        let all = controls(0, i).into_iter();
        all.filter(|v| matches!(v.0, Item::Pet(_)))
    });
    controls(0, 0)
        .into_iter()
        .chain(pets)
        .filter_map(|(item, b)| {
            if !matches!(item, Item::Pet(_))
                && !matches!(item, Item::Hat(i) | Item::Collar(i) if i > 0)
            {
                return None;
            }
            let (w, h) = (b.2 * scale, b.3 * scale);
            let mut pix = Pixmap::new(w as u32, h as u32).unwrap();
            let mid = (w * 0.5, h * 0.5);
            match item {
                Item::Pet(i) => {
                    let mut own = plain;
                    own.pet = i;
                    pet::portrait(&mut pix, own, mid, 0.79 * scale)
                }
                Item::Hat(i) => pet::hat_icon(&mut pix, i, mid, 0.98 * scale),
                Item::Collar(i) => pet::collar_icon(&mut pix, i, mid, 1.1 * scale),
                _ => {}
            }
            if !matches!(item, Item::Pet(_)) {
                edge(&mut pix, scale);
            }
            Some((item, pix))
        })
        .collect()
}

/// A thin line around a picture, so that white parts show on a white button.
fn edge(pix: &mut Pixmap, r: f32) {
    let old = pix.clone();
    let mut shade = old.clone();
    for p in shade.data_mut().as_chunks_mut::<4>().0 {
        let a = p[3] as u32;
        *p = [0xb8, 0x9c, 0x80, 0xff].map(|c| (c * a / 255) as u8);
    }
    pix.data_mut().fill(0);
    for i in 0..12 {
        let (s, c) = (i as f32 / 12. * std::f32::consts::TAU).sin_cos();
        pix.draw_pixmap(
            0,
            0,
            shade.as_ref(),
            &PixmapPaint::default(),
            Transform::from_translate(s * r, c * r),
            None,
        );
    }
    let plain = PixmapPaint::default();
    pix.draw_pixmap(0, 0, old.as_ref(), &plain, Transform::identity(), None);
}

fn option(p: &mut Canvas, c: &Theme, b: Box2, sel: bool, hover: bool) {
    let Box2(x, y, w, h) = b;
    let (edge, d, fill) = match (sel, hover) {
        (true, _) => (c.brown, 2.6, c.blush),
        (_, true) => (c.rose, 2., c.card),
        _ => (c.line, 1.6, c.card),
    };
    let r = (h * 0.5).min(15.);
    p.rect(x, y, w, h, r, edge);
    p.rect(x + d, y + d, w - 2. * d, h - 2. * d, r - d, fill);
}
/// An option with nothing but a word on it.
fn word(p: &mut Canvas, c: &Theme, b: Box2, sel: bool, hover: bool, label: &str) {
    option(p, c, b, sel, hover);
    let base = b.1 + b.3 * 0.5 + 5.5;
    p.text(b.center(), base, 15.5, label, c.cocoa, true, 0.5);
}

fn panel(p: &mut Canvas, s: Settings, pause: bool, ui: &Ui) {
    let t = ui.wishes.theme(s);
    p.rect(0., 0., W, H, 28., t.line);
    p.rect(1.2, 1.2, W - 2.4, H - 2.4, 27., t.paper);
    p.paw(39., 36., 1., t.brown);
    p.text(62., 46., 32., "Pawskip", t.cocoa, true, 0.);

    let Box2(x, y, w, h) = SCENE;
    p.rect(x, y, w, h, 24., t.sky);
    p.ellipse(x + w * 0.5, y + 142., 196., 50., t.rug);
    if pause {
        p.text(x + w * 0.5, y + 28., 16., "Paused", t.cocoa, true, 0.5);
    }
    let title = |p: &mut Canvas, y: f32, name: &str| {
        p.text(EDGE, y, 19., name, t.cocoa, true, 0.);
    };
    let value = |p: &mut Canvas, y: f32, name: &str| {
        p.text(458., y, 15.5, name, t.muted, false, 1.);
    };
    match ui.tab {
        0 => {
            for (y, name, now) in [
                (341., "Companion", PETS[s.pet]),
                (431., "Headwear", HATS[s.hat]),
                (561., "Collar", COLLARS[s.collar]),
                (641., "Cursor", TOYS[s.toy]),
            ] {
                title(p, y, name);
                value(p, y, now);
            }
            title(p, 733., "Pet size");
            value(p, 733., &format!("{} px", s.size));
        }
        1 => {
            title(p, 357., "Movement");
            for (i, (name, about)) in HABITS.iter().enumerate().take(HOTKEY) {
                let y = 384. + 51. * i as f32;
                p.text(EDGE, y + 18., 17., name, t.cocoa, true, 0.);
                p.text(EDGE, y + 37., 14., about, t.muted, false, 0.);
            }
        }
        _ => {
            title(p, 357., "Colors");
            title(p, 407., "When closed");
            for (y, name, about) in [
                (437., STARTUP, "Your pet comes out by itself"),
                (490., HABITS[HOTKEY].0, HABITS[HOTKEY].1),
            ] {
                p.text(EDGE, y + 18., 17., name, t.cocoa, true, 0.);
                p.text(EDGE, y + 37., 14., about, t.muted, false, 0.);
            }
            p.rect(EDGE, 562., INNER, 1.6, 0.8, t.line);
            let name = concat!("Pawskip ", env!("CARGO_PKG_VERSION"));
            p.text(EDGE, 612., 19., name, t.cocoa, true, 0.);
            p.text(EDGE, 632., 14., &ui.news.line(), t.muted, false, 0.);
            for (i, line) in [
                "Runs only on this computer. Nothing you do is recorded,",
                "and it goes online only when you check for updates.",
            ]
            .iter()
            .enumerate()
            {
                let y = 704. + 19. * i as f32;
                p.text(W * 0.5, y, 14., line, t.muted, false, 0.5);
            }
        }
    }

    for (item, b) in controls(ui.tab, ui.kind(s)) {
        let hover = ui.hover == item;
        let Box2(x, y, w, h) = b;
        let cx = b.center();
        match item {
            Item::Close => {
                p.dot(cx, y + 17., 17., if hover { t.rose } else { t.blush });
                p.at(cx, y + 17., 1.).line(
                    "M-4.500-4.500 L4.500 4.500 M-4.500 4.500 L4.500-4.500",
                    2.8,
                    t.cocoa,
                );
            }
            Item::Pause => {
                p.rect(x, y, w, h, 17., if hover { t.cocoa } else { t.brown });
                if pause {
                    p.at(x + 21., 35., 1.).shape("M-4-7 L7 0 L-4 7Z", t.paper);
                } else {
                    for at in [x + 17., x + 24.] {
                        p.rect(at, 28.5, 4., 13., 2., t.paper);
                    }
                }
                let label = if pause { "Resume" } else { "Pause" };
                p.text(cx + 9., 40.5, 16., label, t.paper, true, 0.5);
            }
            Item::Page(i) => {
                let sel = i == ui.tab;
                if sel {
                    p.rect(x, y, w, h, 17., t.brown);
                } else {
                    option(p, t, b, false, hover);
                }
                let ink = if sel { t.paper } else { t.cocoa };
                p.text(cx, y + 22.5, 15.5, PAGES[i], ink, true, 0.5);
            }
            Item::Kind(i) => {
                option(p, t, b, i == ui.kind(s), hover);
                p.text(cx, y + 17.5, 14., KINDS[i].0, t.cocoa, true, 0.5);
            }
            Item::Pet(i) => option(p, t, b, i == s.pet, hover),
            Item::Hat(i) | Item::Collar(i) => {
                let now = if matches!(item, Item::Hat(_)) {
                    s.hat
                } else {
                    s.collar
                };
                option(p, t, b, i == now, hover);
                if i == 0 {
                    let mut none = p.at(cx, y + h * 0.5, 0.62);
                    none.dot(0., 0., 18., t.line);
                    none.dot(0., 0., 13.6, t.card);
                    none.line("M-11 11L11-11", 4.4, t.line);
                }
            }
            Item::Toy(i) => {
                option(p, t, b, i == s.toy, hover);
                let mut at = p.at(cx, y + h * 0.5, if t.dark { 0.68 } else { 0.78 });
                if t.dark {
                    toys::sticker_toy(&mut at, i, Pose::default());
                } else {
                    toys::toy(&mut at, i, Pose::default());
                }
            }
            Item::Closing(i) => word(p, t, b, (i == 1) == s.quit, hover, CLOSING[i]),
            Item::Moves(i) => word(p, t, b, (i == 1) == s.chase, hover, MOVES[i]),
            Item::Theme(i) => word(p, t, b, i == s.theme, hover, THEMES[i]),
            Item::Update => word(p, t, b, false, hover, ui.news.action()),
            Item::Habit(i) => switch(p, t, y + 11., s.on[i], hover),
            Item::Startup => switch(p, t, y + 11., ui.startup, hover),
            Item::Size => {
                let f = (s.size - Settings::MIN) as f32 / (Settings::MAX - Settings::MIN) as f32;
                p.rect(x, y + 13., w, 8., 4., t.line);
                p.rect(x, y + 13., (w - 8.) * f + 8., 8., 4., t.rose);
                let knob = x + 4. + (w - 8.) * f;
                p.dot(knob, y + 17., 11.5, if hover { t.cocoa } else { t.brown });
                p.dot(knob, y + 17., 7.4, t.card);
            }
            _ => {}
        }
        if let Some((_, pix)) = ui.thumbs.iter().find(|v| v.0 == item) {
            let k = p.t.sx;
            p.pix.draw_pixmap(
                (x * k).round() as i32,
                (y * k).round() as i32,
                pix.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
        if ui.focus == item {
            ring(p, t, b);
        }
    }
    if let Some(card) = ui.card(s) {
        question(p, t, ui, card);
    }
}
fn ring(p: &mut Canvas, t: &Theme, Box2(x, y, w, h): Box2) {
    p.stroke(&round(x - 2., y - 2., w + 4., h + 4., 17.), 2., t.ring);
}
fn switch(p: &mut Canvas, t: &Theme, y: f32, on: bool, hover: bool) {
    let fill = match (on, hover) {
        (true, false) => t.brown,
        (true, true) => t.cocoa,
        (false, true) => t.rose,
        _ => t.off,
    };
    p.rect(420., y, 38., 22., 11., fill);
    p.dot(if on { 447. } else { 431. }, y + 11., 8., t.card);
}
fn question(p: &mut Canvas, t: &Theme, ui: &Ui, (title, about, answers): Card) {
    p.rect(1.2, 276., W - 2.4, H - 277.2, 26., t.veil);
    let Box2(x, y, w, h) = CARD_BOX;
    p.rect(x, y, w, h, 26., t.brown);
    p.rect(x + 2.6, y + 2.6, w - 5.2, h - 5.2, 23.4, t.card);
    p.paw(x + w * 0.5, y + 41., 0.95, t.rose);
    let mid = x + w * 0.5;
    p.text(mid, y + 90., 25., title, t.cocoa, true, 0.5);
    for (i, line) in about.iter().enumerate() {
        let y = y + 117. + 21. * i as f32;
        p.text(mid, y, 16.5, line, t.muted, false, 0.5);
    }
    for (item, b, label) in [
        (Item::Later, LATER, answers[0]),
        (Item::Yes, YES, answers[1]),
    ] {
        let (yes, hover) = (item == Item::Yes, ui.hover == item);
        if yes {
            p.rect(
                b.0,
                b.1,
                b.2,
                b.3,
                21.,
                if hover { t.cocoa } else { t.brown },
            );
        } else {
            option(p, t, b, false, hover);
        }
        let ink = if yes { t.paper } else { t.cocoa };
        p.text(b.center(), b.1 + 27., 17., label, ink, true, 0.5);
        if ui.focus == item {
            ring(p, t, b);
        }
    }
}

pub fn size_at(x: f32) -> u8 {
    let along = ((x - SIZE.0 - 4.) / (SIZE.2 - 8.)).clamp(0., 1.);
    Settings::MIN + ((Settings::MAX - Settings::MIN) as f32 * along).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gallery() {
        let mut ui = Ui::default();
        let base = Settings {
            asked: true,
            ..Settings::default()
        };
        let night = Wishes {
            dark: true,
            ..Wishes::default()
        };
        let bold = Wishes {
            contrast: true,
            ..Wishes::default()
        };
        let white = Settings {
            pet: 7,
            hat: 10,
            collar: 3,
            size: 110,
            toy: 6,
            quit: true,
            chase: false,
            ..base
        };
        let dog = Settings {
            pet: WHITE_HUSKY,
            collar: LATTE,
            ..base
        };
        for (i, (s, tab, wishes)) in [
            (base, 0, Wishes::default()),
            (white, 0, night),
            (white, 1, Wishes::default()),
            (base, 1, night),
            (white, 2, Wishes::default()),
            (base, 2, night),
            (base, 0, bold),
            (Settings::default(), 0, Wishes::default()),
            (dog, 0, Wishes::default()),
            (dog, 0, night),
        ]
        .into_iter()
        .enumerate()
        {
            ui.dirty = true;
            (ui.tab, ui.wishes) = (tab, wishes);
            for f in 0..100 {
                ui.compose(s, false, 1.2 + i as f64 * 4.4 + f as f64 / 60., 1.);
            }
            ui.compose(s, false, 2.9 + i as f64 * 4.4, 2.)
                .unwrap()
                .0
                .save_png(format!("target/panel{i}.png"))
                .unwrap();
        }
        for (i, note) in [Note::Login, Note::Mice, Note::Blind]
            .into_iter()
            .enumerate()
        {
            (ui.dirty, ui.note) = (true, Some(note));
            ui.compose(base, false, 50. + i as f64, 2.)
                .unwrap()
                .0
                .save_png(format!("target/note{i}.png"))
                .unwrap();
        }
    }
    #[test]
    fn everything_has_a_name() {
        let mut ui = Ui::default();
        let notes = [None, Some(Note::Login), Some(Note::Mice), Some(Note::Blind)];
        for (asked, note) in notes.map(|n| (true, n)).into_iter().chain([(false, None)]) {
            let s = Settings {
                asked,
                ..Settings::default()
            };
            ui.note = note;
            for tab in 0..PAGES.len() {
                ui.tab = tab;
                let all = parts(&ui, s, false);
                assert!(all.iter().all(|p| p.label.len() > 3));
                for (i, a) in all.iter().enumerate() {
                    assert!(all[..i].iter().all(|b| a.label != b.label), "{}", a.label);
                }
                // Tab reaches everything once and the X at the very end.
                ui.focus = Item::Blank;
                for p in &all {
                    ui.next(false, s);
                    assert_eq!(ui.focus, p.item);
                }
                assert_eq!(ui.focus, Item::Close);
            }
        }
    }
    #[test]
    fn partial_updates_match_a_full_redraw() {
        let s = Settings::default();
        let mut ui = Ui::default();
        for f in 0..400 {
            ui.compose(s, false, 5. + f as f64 / 30., 1.);
        }
        let (base, pet, toy) = (
            ui.base.clone().unwrap(),
            ui.pet.clone().unwrap(),
            ui.toy.clone().unwrap().1,
        );
        let page = ui.page.clone().unwrap();
        let d = ui.drawn;
        assert!(pet.width() > toy.width());
        // Outside the current pictures the panel is exactly the background.
        for y in 0..page.height() as i32 {
            for x in 0..page.width() as i32 {
                if x < d[0] || y < d[1] || x >= d[2] || y >= d[3] {
                    assert_eq!(
                        page.pixel(x as u32, y as u32),
                        base.pixel(x as u32, y as u32)
                    );
                }
            }
        }
    }
    #[test]
    fn the_playground_naps_and_wakes() {
        let mut ui = Ui::default();
        let s = Settings::default();
        let run = |ui: &mut Ui, from: f64, to: f64| {
            let mut t = from;
            let mut frames = 0;
            while t < to {
                frames += ui.play(s, false, t, 1.).is_some() as i32;
                t += 1. / 60.;
            }
            frames
        };
        ui.dirty = true;
        ui.base(s, false, 1.);
        run(&mut ui, 1., 30.);
        assert!(!ui.demo.asleep());
        run(&mut ui, 30., 40.);
        assert!(ui.demo.asleep());
        // Half of the 120 steps, just enough for the drifting letters.
        assert!(run(&mut ui, 40., 42.) < 65);
        ui.hover = Item::Preview;
        ui.mouse = Pt(100., 150.);
        ui.touched = true;
        run(&mut ui, 42., 42.4);
        assert!(!ui.demo.asleep());
    }
    #[test]
    fn controls_match_art() {
        for (tab, kind, ask) in [
            (0, 0, false),
            (0, 1, false),
            (0, 2, false),
            (1, 0, false),
            (2, 0, false),
            (0, 0, true),
        ] {
            let all = items(tab, kind, ask);
            for (item, b) in &all {
                assert_eq!(hit(Pt(b.center(), b.1 + b.3 * 0.5), tab, kind, ask), *item);
                assert!(b.0 >= 0. && b.0 + b.2 <= W && b.1 + b.3 <= H);
                // Nothing lies on top of something else.
                for (other, o) in &all {
                    let apart = b.0 + b.2 <= o.0 || o.0 + o.2 <= b.0;
                    let apart = apart || b.1 + b.3 <= o.1 || o.1 + o.3 <= b.1;
                    assert!(item == other || apart, "{item:?} {other:?}");
                }
            }
        }
        assert_eq!(size_at(-1.), Settings::MIN);
        assert_eq!(size_at(500.), Settings::MAX);
    }
}
