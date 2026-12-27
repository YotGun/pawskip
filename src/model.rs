use crate::{
    figure::{Act, Antic, NUDGES, TAP},
    rig::TILT,
};
use std::{
    f32::consts::{PI, TAU},
    fs,
    ops::{Add, Mul, Sub},
    path::PathBuf,
};

pub const PETS: [&str; 4] = ["Tabby", "Ginger", "Tuxedo", "Bunny"];
pub const HATS: [&str; 8] = [
    "None",
    "Bunny hood",
    "Strawberry",
    "Blue bow",
    "Frog",
    "Sprout",
    "Crown",
    "Party hat",
];
pub const TOYS: [&str; 6] = ["Ball", "Yarn", "Mouse", "Fish", "Feather", "System"];
/// How the pet moves.
pub const MOVES: [&str; 2] = ["Follow", "Chase"];
/// What the X on the panel does.
pub const CLOSING: [&str; 2] = [
    if cfg!(windows) {
        "Hide to tray"
    } else {
        "Hide to Dock"
    },
    "Quit",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub pet: usize,
    pub hat: usize,
    pub toy: usize,
    pub collar: bool,
    pub size: u8,
    /// The X quits instead of hiding the panel.
    pub quit: bool,
    /// Runs after the pointer at its own speed instead of keeping up.
    pub chase: bool,
    /// The question about starting with the computer was answered.
    pub asked: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            pet: 0,
            hat: 0,
            toy: 0,
            collar: true,
            size: 72,
            quit: false,
            chase: true,
            asked: false,
        }
    }
}

fn location() -> Option<PathBuf> {
    #[cfg(windows)]
    let root = PathBuf::from(std::env::var_os("APPDATA")?);
    #[cfg(not(windows))]
    let root = PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support");
    Some(root.join("Pawskip").join("preferences"))
}
impl Settings {
    pub const MIN: u8 = 44;
    pub const MAX: u8 = 140;
    /// Earlier versions had a slider here, and its last step had no limit.
    const FOLLOW: usize = 18;
    /// Top speed in points per second. Nothing means that it always keeps up.
    pub fn top(self) -> Option<f32> {
        self.chase.then_some(700.)
    }
    fn parse(s: &str) -> Option<Self> {
        let mut values = s.split_whitespace().map(str::parse::<usize>);
        let mut next = || values.next()?.ok();
        let (pet, hat, toy, collar, size) = (next()?, next()?, next()?, next()?, next()?);
        if pet >= PETS.len() || hat >= HATS.len() || toy >= TOYS.len() || collar > 1 {
            return None;
        }
        Some(Self {
            pet,
            hat,
            toy,
            collar: collar == 1,
            size: size.clamp(Self::MIN as _, Self::MAX as _) as u8,
            // Missing from files saved by earlier versions.
            quit: next() == Some(1),
            chase: next().is_none_or(|v| v < Self::FOLLOW),
            asked: next() == Some(1),
        })
    }
    pub fn load() -> Self {
        location()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| Self::parse(&s))
            .unwrap_or_default()
    }
    pub fn save(self) {
        if let Some(p) = location() {
            let _ = fs::create_dir_all(p.parent().unwrap());
            let tmp = p.with_extension("tmp");
            let data = format!(
                "{} {} {} {} {} {} {} {}\n",
                self.pet,
                self.hat,
                self.toy,
                self.collar as u8,
                self.size,
                self.quit as u8,
                if self.chase { 5 } else { Self::FOLLOW },
                self.asked as u8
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
    scroll: f32,
    rolled: f32,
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
}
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
const HABITS: [Antic; 3] = [Antic::Wash, Antic::Scratch, Antic::Stretch];
impl Default for Chase {
    fn default() -> Self {
        Self {
            pos: Pt::default(),
            act: Act {
                tap: 9.,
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
            rush: RUSH,
            galloping: false,
            pace: 0.,
            sprint: 0.,
            skid: 0.,
            nap: 0.,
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
    /// The page scrolled, so the pet curls up and rolls along.
    pub fn scroll(&mut self, amount: f32) {
        self.scroll = (self.scroll + amount * 0.014).clamp(-5., 5.);
        self.rolled = 0.;
        self.nap = 0.;
        self.quiet = self.quiet.min(0.3);
        self.antic = Antic::None;
    }
    /// The volume changed, so the pet has something to say.
    pub fn meow(&mut self) {
        self.act.meow = 1.3;
        self.nap = 0.;
        self.quiet = self.quiet.min(0.3);
        self.antic = Antic::None;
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
        let k = size / 100.;
        let depth = TILT.sin();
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
        q.startle += dt;
        self.hold = if down { self.hold + dt } else { 0. };
        q.hold = self.hold > 0.15 && self.quiet > 0.05 && q.drag < 0.2;
        if tapped {
            // Each button has its own paw and the middle one takes both.
            q.tap = 0.;
            q.left = match fresh {
                0 => !q.left,
                b => b & 1 != 0,
            };
            q.both = fresh & 4 != 0;
            self.quiet = 0.;
            self.antic = Antic::None;
        }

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
        if hard >= 6 && q.tumble <= 0. && q.dizzy <= 0. {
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

        // Pick a new idle trick each time the pointer comes to rest.
        if self.quiet < START {
            self.antic = Antic::None;
        } else if self.antic == Antic::None {
            let near = self.toy && !precision && dist < 75.;
            self.antic = if near {
                GAMES[self.round % GAMES.len()]
            } else {
                HABITS[self.round % HABITS.len()]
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
        // That is falling over, circling and standing on the hind legs.
        let rooted = q.tumble > 0. || self.purr > 0. || (q.both && q.tap < TAP);
        if rooted {
            // The chase goes on once it is back on its feet.
        } else if self.dragging {
            goal = mouse - Pt(dir.0 * k, dir.1 * k * depth) * 27.;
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
            self.rush = (self.rush * (1. + 5. * dt)).min(f32::MAX);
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
        if v > 12. && self.quiet < START {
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
        }
        if self.purr > 0. && q.tumble <= 0. {
            // Purring pets turn in a happy little circle.
            q.yaw = wrap(q.yaw + dt * TAU / 2.4);
        } else {
            q.yaw = wrap(
                q.yaw
                    + wrap(want - q.yaw) * (1. - (-dt * if rest > 0.75 { 7. } else { 14. }).exp()),
            );
        }

        // Curl up while the page moves and finish the last turn afterwards.
        self.rolled += dt;
        let curl = (self.rolled < 0.32 && q.tumble <= 0.) as u8 as f32;
        if curl > 0. {
            // On the move, the ball rolls over the ground.
            self.scroll = (self.scroll + v * dt / 17.).clamp(-5., 5.);
        }
        let turn = (self.scroll * (1. - (-dt * 14.).exp())).clamp(-15. * dt, 15. * dt);
        self.scroll -= turn;
        q.spin = wrap(q.spin + turn);
        if curl == 0. {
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
            || self.purr > 0.
            || curl > 0.
            || q.meow > 0.
            || self.dragging
            || self.load
            || q.hold
            || q.tap < 0.6
            || q.tumble > 0.
            || q.startle < 0.3;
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
        ease(&mut q.wash, on(1.45, 2.9) * !itch as u8 as f32, 11.);
        ease(&mut q.scratch, on(1.4, 2.9) * itch as u8 as f32, 9.);
        ease(&mut q.yawn, on(3.2, 3.75), 9.);
        ease(&mut q.lie, on(3.9, 1e9), 3.2);
        ease(&mut q.doze, on(3.1, 1e9) * 0.5 + on(4.3, 1e9) * 0.5, 3.);
        self.nap = if self.asleep() { self.nap + dt } else { 0. };
        self.act.hush = smooth(self.nap + 2. - DEEP);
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
        assert!(Settings::parse("0 9 0 1 72").is_none());
        assert!(Settings::parse("0 0 6 1 72").is_none());
        assert_eq!(
            Settings::parse("0 3 1 0 250").unwrap(),
            Settings {
                hat: 3,
                toy: 1,
                collar: false,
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
        assert!(Settings::default().collar);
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
                2 => c.scroll(5.),
                _ => c.meow(),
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
                assert!((c.pos - from).len() * 60. < 2600.);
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
            c.scroll(20.);
            hold(&mut c, Pt(400., 400.), 1);
        }
        assert!(c.act.curl > 0.9 && c.act.spin != 0.);
        hold(&mut c, Pt(400., 400.), 90);
        assert!(c.act.curl == 0. && c.act.spin == 0.);
        c.meow();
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
