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

// Everything is mixed from the rabbit sticker, warm brown, cream and ear pink.
const PAPER: u32 = 0xfaf2e6;
const CARD: u32 = 0xfffcf6;
const LINE: u32 = 0xeadcc8;
const BROWN: u32 = 0xa57d56;
const COCOA: u32 = 0x5b4231;
const MUTED: u32 = 0x8a6d55;
const BLUSH: u32 = 0xf7dcd5;
const ROSE: u32 = 0xe3a39b;
const SKY: u32 = 0xb9d6dc;
const RUG: u32 = 0xcbe2e4;

#[derive(PartialEq, Eq, Clone, Copy, Debug, Default)]
pub enum Item {
    #[default]
    Blank,
    Drag,
    Pause,
    Close,
    Preview,
    Collar,
    Pet(usize),
    Hat(usize),
    Toy(usize),
    Size,
    Moves(usize),
    Closing(usize),
    Startup,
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
const COLLAR: Box2 = Box2(278., 281., 180., 32.);
const SIZE: Box2 = Box2(22., 627., 206., 32.);
const MOVING: f32 = 252.;
const STARTUP: Box2 = Box2(22., 713., 436., 32.);
const CARD_BOX: Box2 = Box2(48., 330., 384., 236.);
const LATER: Box2 = Box2(72., 500., 160., 42.);
const YES: Box2 = Box2(248., 500., 160., 42.);

fn cell(i: usize, num: usize, y: f32, h: f32) -> Box2 {
    let space = if num > 6 { 6. } else { 8. };
    let step = (INNER + space) / num as f32;
    Box2(EDGE + step * i as f32, y, step - space, h)
}
fn items(ask: bool) -> impl Iterator<Item = (Item, Box2)> {
    // While the question is open, only its answers and the X work.
    let open = [(Item::Close, CLOSE), (Item::Later, LATER), (Item::Yes, YES)];
    open.into_iter()
        .filter(move |_| ask)
        .chain(controls().filter(move |_| !ask))
}
fn controls() -> impl Iterator<Item = (Item, Box2)> {
    use Item::*;
    [
        (Pause, PAUSE),
        (Close, CLOSE),
        (Preview, SCENE),
        (Collar, COLLAR),
    ]
    .into_iter()
    .chain((0..PETS.len()).map(|i| (Pet(i), cell(i, PETS.len(), 319., 86.))))
    .chain((0..HATS.len()).map(|i| (Hat(i), cell(i, HATS.len(), 443., 50.))))
    .chain((0..TOYS.len()).map(|i| (Toy(i), cell(i, TOYS.len(), 531., 52.))))
    .chain([(Size, SIZE)])
    .chain((0..MOVES.len()).map(|i| (Moves(i), Box2(MOVING + 107. * i as f32, 628., 99., 34.))))
    .chain((0..CLOSING.len()).map(|i| (Closing(i), Box2(178. + 144. * i as f32, 670., 136., 34.))))
    .chain([(Startup, STARTUP)])
}
pub fn hit(m: Pt, ask: bool) -> Item {
    items(ask)
        .find_map(|(item, b)| b.contains(m).then_some(item))
        .unwrap_or(if m.1 < 65. { Item::Drag } else { Item::Blank })
}

#[derive(Default)]
pub struct Ui {
    pub hover: Item,
    pub focus: Item,
    /// The size slider is being dragged.
    pub sliding: bool,
    /// Starts with the computer.
    pub startup: bool,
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
    #[cfg(any(windows, test))]
    page: Option<Pixmap>,
    #[cfg(any(windows, test))]
    drawn: [i32; 4],
    woke: f32,
    thumbs: Vec<(Item, Pixmap)>,
    demo: Chase,
    clock: f32,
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
    pub fn next(&mut self, backward: bool, ask: bool) {
        let buttons: Vec<_> = items(ask).map(|v| v.0).collect();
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
        t: f32,
        scale: f32,
    ) -> Option<(&Pixmap, (i32, i32))> {
        let dt = t - self.clock;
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
            } else {
                wander(t - self.woke)
            };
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
            self.demo.toy = s.toy != 5;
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
            self.motion.step(s.toy, dt, shift, !self.demo.asleep());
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
    #[cfg(any(windows, test))]
    pub fn compose(
        &mut self,
        s: Settings,
        pause: bool,
        t: f32,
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
        collar: false,
        ..Settings::default()
    };
    controls()
        .filter_map(|(item, b)| {
            let (w, h) = match item {
                Item::Pet(_) => (b.2, 62.),
                Item::Hat(i) if i > 0 => (b.2, b.3),
                Item::Collar => (48., 34.),
                _ => return None,
            };
            let mut pix = Pixmap::new((w * scale) as u32, (h * scale) as u32).unwrap();
            let mid = (w * scale * 0.5, h * scale * 0.5);
            match item {
                Item::Pet(i) => {
                    pet::portrait(&mut pix, Settings { pet: i, ..plain }, mid, 0.98 * scale)
                }
                Item::Hat(i) => pet::hat_icon(&mut pix, i, mid, scale),
                _ => pet::collar_icon(&mut pix, mid, scale),
            }
            Some((item, pix))
        })
        .collect()
}

fn option(p: &mut Canvas, b: Box2, sel: bool, hover: bool) {
    let Box2(x, y, w, h) = b;
    let (edge, d, fill) = match (sel, hover) {
        (true, _) => (BROWN, 2.6, BLUSH),
        (_, true) => (ROSE, 2., CARD),
        _ => (LINE, 1.6, CARD),
    };
    p.rect(x, y, w, h, 16., edge);
    p.rect(x + d, y + d, w - 2. * d, h - 2. * d, 16. - d, fill);
}

fn panel(p: &mut Canvas, s: Settings, pause: bool, ui: &Ui) {
    p.rect(0., 0., W, H, 28., LINE);
    p.rect(1.2, 1.2, W - 2.4, H - 2.4, 27., PAPER);
    p.paw(39., 36., 1., BROWN);
    p.text(62., 46., 32., "Pawskip", COCOA, true, 0.);

    let Box2(x, y, w, h) = SCENE;
    p.rect(x, y, w, h, 24., SKY);
    p.ellipse(x + w * 0.5, y + 142., 196., 50., RUG);
    if pause {
        p.text(x + w * 0.5, y + 28., 16., "Paused", MUTED, true, 0.5);
    }
    for (y, name) in [
        (303., "Companion"),
        (434., "Headwear"),
        (522., "Cursor"),
        (620., "Pet size"),
        (693., "When closed"),
        (
            735.,
            if cfg!(windows) {
                "Start with Windows"
            } else {
                "Start at login"
            },
        ),
    ] {
        p.text(EDGE, y, 19., name, COCOA, true, 0.);
    }
    p.text(458., 434., 15.5, HATS[s.hat], MUTED, false, 1.);
    p.text(458., 522., 15.5, TOYS[s.toy], MUTED, false, 1.);
    p.rect(EDGE, 594., INNER, 1.6, 0.8, LINE);
    p.text(MOVING, 620., 19., "Movement", COCOA, true, 0.);
    p.text(
        228.,
        620.,
        15.5,
        &format!("{} px", s.size),
        MUTED,
        false,
        1.,
    );

    let ask = !s.asked;
    for (item, b) in controls() {
        let hover = ui.hover == item;
        let Box2(x, y, w, h) = b;
        let cx = b.center();
        match item {
            Item::Close => {
                p.dot(cx, y + 17., 17., if hover { ROSE } else { BLUSH });
                p.at(cx, y + 17., 1.).line(
                    "M-4.500-4.500 L4.500 4.500 M-4.500 4.500 L4.500-4.500",
                    2.8,
                    COCOA,
                );
            }
            Item::Pause => {
                p.rect(x, y, w, h, 17., if hover { COCOA } else { BROWN });
                if pause {
                    p.at(x + 21., 35., 1.).shape("M-4-7 L7 0 L-4 7Z", PAPER);
                } else {
                    for at in [x + 17., x + 24.] {
                        p.rect(at, 28.5, 4., 13., 2., PAPER);
                    }
                }
                let label = if pause { "Resume" } else { "Pause" };
                p.text(cx + 9., 40.5, 16., label, PAPER, true, 0.5);
            }
            Item::Collar => {
                let ink = if hover { COCOA } else { MUTED };
                p.text(412., 302.5, 15.5, "Bell collar", ink, false, 1.);
                switch(p, 286., s.collar);
            }
            Item::Pet(i) => {
                option(p, b, i == s.pet, hover);
                p.text(cx, y + 78., 15., PETS[i], COCOA, true, 0.5);
            }
            Item::Hat(i) => {
                option(p, b, i == s.hat, hover);
                if i == 0 {
                    let mut none = p.at(cx, y + h * 0.5, 0.62);
                    none.dot(0., 0., 18., LINE);
                    none.dot(0., 0., 13.6, CARD);
                    none.line("M-11 11L11-11", 4.4, LINE);
                }
            }
            Item::Toy(i) => {
                option(p, b, i == s.toy, hover);
                toys::toy(&mut p.at(cx, y + h * 0.5, 0.86), i, Pose::default());
            }
            Item::Closing(i) => {
                option(p, b, (i == 1) == s.quit, hover);
                p.text(cx, y + 22.5, 15.5, CLOSING[i], COCOA, true, 0.5);
            }
            Item::Moves(i) => {
                option(p, b, (i == 1) == s.chase, hover);
                p.text(cx, y + 22.5, 15.5, MOVES[i], COCOA, true, 0.5);
            }
            Item::Startup => switch(p, y + 5., ui.startup),
            Item::Size => {
                let t = (s.size - Settings::MIN) as f32 / (Settings::MAX - Settings::MIN) as f32;
                p.rect(x, y + 13., w, 8., 4., LINE);
                p.rect(x, y + 13., (w - 8.) * t + 8., 8., 4., ROSE);
                let knob = x + 4. + (w - 8.) * t;
                p.dot(knob, y + 17., 11.5, if hover { COCOA } else { BROWN });
                p.dot(knob, y + 17., 7.4, CARD);
            }
            _ => {}
        }
        if let Some((_, pix)) = ui.thumbs.iter().find(|v| v.0 == item) {
            let (px, py) = match item {
                Item::Pet(_) => (x, y + 3.),
                Item::Collar => (x + 10., y - 1.),
                _ => (x, y),
            };
            let k = p.t.sx;
            p.pix.draw_pixmap(
                (px * k).round() as i32,
                (py * k).round() as i32,
                pix.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
        if ui.focus == item {
            ring(p, b);
        }
    }
    if ask {
        question(p, ui);
    }
}
fn ring(p: &mut Canvas, Box2(x, y, w, h): Box2) {
    p.stroke(&round(x - 2., y - 2., w + 4., h + 4., 17.), 2., 0x4f8d97);
}
fn switch(p: &mut Canvas, y: f32, on: bool) {
    p.rect(420., y, 38., 22., 11., if on { BROWN } else { 0xd8c9b5 });
    p.dot(if on { 447. } else { 431. }, y + 11., 8., CARD);
}
/// Asked once, on the first start.
fn question(p: &mut Canvas, ui: &Ui) {
    p.rect(1.2, 276., W - 2.4, H - 277.2, 26., 0xd8faf2e6);
    let Box2(x, y, w, h) = CARD_BOX;
    p.rect(x, y, w, h, 26., BROWN);
    p.rect(x + 2.6, y + 2.6, w - 5.2, h - 5.2, 23.4, CARD);
    p.paw(x + w * 0.5, y + 41., 0.95, ROSE);
    let mid = x + w * 0.5;
    p.text(mid, y + 90., 25., "Nice to meet you!", COCOA, true, 0.5);
    for (i, line) in [
        "Should your pet come out by itself",
        "whenever you start your computer?",
    ]
    .iter()
    .enumerate()
    {
        p.text(
            mid,
            y + 117. + 21. * i as f32,
            16.5,
            line,
            MUTED,
            false,
            0.5,
        );
    }
    for (item, b, label) in [
        (Item::Later, LATER, "Not now"),
        (Item::Yes, YES, "Yes, please"),
    ] {
        let (yes, hover) = (item == Item::Yes, ui.hover == item);
        if yes {
            p.rect(b.0, b.1, b.2, b.3, 21., if hover { COCOA } else { BROWN });
        } else {
            option(p, b, false, hover);
        }
        p.text(
            b.center(),
            b.1 + 27.,
            17.,
            label,
            if yes { PAPER } else { COCOA },
            true,
            0.5,
        );
        if ui.focus == item {
            ring(p, b);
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
        for (i, s) in [
            Settings {
                asked: true,
                ..Settings::default()
            },
            Settings {
                toy: 1,
                hat: 2,
                asked: true,
                ..Settings::default()
            },
            Settings {
                pet: 3,
                hat: 0,
                collar: false,
                size: 110,
                toy: 0,
                quit: true,
                chase: false,
                asked: true,
            },
            Settings::default(),
        ]
        .into_iter()
        .enumerate()
        {
            ui.dirty = true;
            for f in 0..100 {
                ui.compose(s, false, 1.2 + i as f32 * 4.4 + f as f32 / 60., 1.);
            }
            ui.compose(s, false, 2.9 + i as f32 * 4.4, 2.)
                .unwrap()
                .0
                .save_png(format!("target/panel{i}.png"))
                .unwrap();
        }
    }
    #[test]
    fn partial_updates_match_a_full_redraw() {
        let s = Settings::default();
        let mut ui = Ui::default();
        for f in 0..400 {
            ui.compose(s, false, 5. + f as f32 / 30., 1.);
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
        let run = |ui: &mut Ui, from: f32, to: f32| {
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
        for ask in [false, true] {
            for (item, b) in items(ask) {
                assert_eq!(hit(Pt(b.center(), b.1 + b.3 * 0.5), ask), item);
            }
        }
        assert_eq!(size_at(-1.), Settings::MIN);
        assert_eq!(size_at(500.), Settings::MAX);
    }
}
