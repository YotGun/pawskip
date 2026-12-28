//! Skeletons and poses. Lengths are model units, with a standing pet about
//! 100 units tall. The figure faces +z and stands on y = 0.
use crate::{
    coat::{Look, Mat},
    dog,
    model::{bunny, smooth, Say, Settings},
    rig::*,
    wear,
};
use std::f32::consts::{PI, TAU};

macro_rules! key {
    ($($f:ident),+) => {
        /// One blendable pose.
        #[derive(Clone, Copy, Debug, Default)]
        pub struct Key { $(pub $f: f32,)+ pub paw: [V; 4] }
        impl Key {
            pub fn mix(self, o: Key, t: f32) -> Key {
                let paw = std::array::from_fn(|i| self.paw[i].mix(o.paw[i], t));
                Key { $($f: self.$f + (o.$f - self.$f) * t,)+ paw }
            }
            /// Adds `t` times another pose, which may be a difference of two.
            pub fn plus(self, o: Key, t: f32) -> Key {
                let paw = std::array::from_fn(|i| self.paw[i] + o.paw[i] * t);
                Key { $($f: self.$f + o.$f * t,)+ paw }
            }
        }
    };
}
key!(
    hip_y, hip_z, chest_y, chest_z, arch, neck_y, neck_z, nod, turn, lean, tail_up, tail_curl,
    tail_side, ear_back, ear_out, ear_l, ear_r, flop, perk, lid, lift, roll, twist, bow, jaw,
    tongue
);

/// Things a bored pet does by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Antic {
    #[default]
    None,
    Wash,
    Scratch,
    /// Rolls the toy away with one paw and then the other.
    Push,
    /// Wiggles, leaps on the toy and lets go.
    Pounce,
    Stretch,
}
impl Antic {
    /// Seconds the trick takes before the usual routine goes on.
    pub fn length(self) -> f32 {
        match self {
            Antic::Push => 2.1,
            Antic::Pounce => 1.9,
            Antic::Stretch => 1.7,
            _ => 0.,
        }
    }
}
/// When each paw touches the toy during a push.
pub const NUDGES: [f32; 2] = [0.35, 1.2];

/// Everything the animation needs for one frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Act {
    pub t: f32,
    /// Direction on the ground. Zero faces the viewer.
    pub yaw: f32,
    pub walk: f32,
    pub run: f32,
    pub phase: f32,
    pub sit: f32,
    pub wash: f32,
    pub lie: f32,
    pub doze: f32,
    /// Seconds since the last click, or a large number.
    pub tap: f32,
    /// The same for the click before, whose paw may still be busy.
    pub past: f32,
    pub hold: bool,
    pub left: bool,
    /// Offset of the pointer from the feet, in model units on the ground.
    pub ball: (f32, f32),
    pub startle: f32,
    pub tumble: f32,
    /// Spiral eyes, while falling over and for a moment after.
    pub dizzy: f32,
    pub both: bool,
    pub antic: Antic,
    /// Seconds into the trick.
    pub at: f32,
    pub scratch: f32,
    pub yawn: f32,
    pub love: f32,
    pub brake: f32,
    /// Both front paws push whatever is being dragged.
    pub drag: f32,
    /// Rolled into a ball, turned by `spin`.
    pub curl: f32,
    pub spin: f32,
    /// Seconds left of a meow.
    pub meow: f32,
    pub say: Say,
    /// Tilts its head at a link.
    pub curious: f32,
    /// Watches someone type.
    pub typing: f32,
    /// How far hats and bows lag behind. Forward, sideways and up.
    pub sway: (f32, f32, f32),
    pub load: f32,
    /// No more letters over a sleeper.
    pub hush: f32,
    /// The rest is for dogs. Quick clicks make them dig.
    pub dig: f32,
    /// On its back for a belly rub.
    pub belly: f32,
    /// The page moved sideways when the roll began, and which way it turns.
    pub aside: bool,
    pub way: f32,
    /// The circle before lying down, from 0 to 1.
    pub settle: f32,
    /// Where a dog's tail is in its swing, and how happy it is about it.
    pub wag: (f32, f32),
    /// The grip of a dog that holds on to the toy.
    pub tug: f32,
    /// What is left of a move that was cut short, on top of the pose.
    pub slip: Key,
}

pub const TAP: f32 = 0.36;

pub const FL: usize = 0;
pub const FR: usize = 1;
pub const BL: usize = 2;
pub const BR: usize = 3;

pub fn paws(front: (f32, f32), back: (f32, f32), spread: (f32, f32)) -> [V; 4] {
    [
        V(-spread.0, front.0, front.1),
        V(spread.0, front.0, front.1),
        V(-spread.1, back.0, back.1),
        V(spread.1, back.0, back.1),
    ]
}
pub fn stand(bunny: bool) -> Key {
    Key {
        hip_y: if bunny { 21.5 } else { 22.5 },
        hip_z: -14.,
        chest_y: if bunny { 20.5 } else { 22.5 },
        chest_z: 9.,
        arch: if bunny { 3. } else { 0. },
        neck_y: 22.,
        neck_z: 11.,
        nod: if bunny { -0.2 } else { -0.12 },
        turn: 0.,
        lean: 0.,
        tail_up: 0.5,
        tail_curl: 0.85,
        tail_side: 0.45,
        ear_back: if bunny { 0.12 } else { 0. },
        ear_out: 0.,
        ear_l: 0.,
        ear_r: 0.,
        flop: 0.,
        perk: 0.,
        lid: 0.,
        lift: 0.,
        roll: 0.,
        twist: 0.,
        bow: 0.,
        jaw: 0.,
        tongue: 0.,
        paw: paws((4.2, 13.), (4.2, -14.), (6.8, 8.)),
    }
}
pub fn sit(bunny: bool) -> Key {
    Key {
        hip_y: if bunny { 14.5 } else { 15.5 },
        hip_z: if bunny { -6. } else { -8. },
        chest_y: 35.,
        chest_z: 1.5,
        arch: -1.,
        neck_y: 22.,
        neck_z: 5.5,
        nod: -0.12,
        tail_up: -0.25,
        tail_curl: 0.1,
        tail_side: 1.5,
        ear_back: 0.,
        ear_out: if bunny { 0.16 } else { 0. },
        paw: if bunny {
            // A bunny sits up with both forepaws held to its chest.
            [
                V(-6., 29., 15.),
                V(6., 27., 16.),
                V(-8.5, 4., 0.),
                V(8.5, 4., 0.),
            ]
        } else {
            paws((4.2, 11.), (4., 6.), (5.6, 12.5))
        },
        ..stand(bunny)
    }
}
fn loaf(bunny: bool) -> Key {
    Key {
        hip_y: if bunny { 18. } else { 16.5 },
        hip_z: if bunny { -8. } else { -9. },
        chest_y: if bunny { 16.5 } else { 14.8 },
        chest_z: 7.,
        arch: 2.,
        neck_y: if bunny { 2. } else { 8. },
        neck_z: if bunny { 9. } else { 11. },
        nod: if bunny { -0.02 } else { 0.06 },
        tail_up: -0.2,
        tail_curl: 0.,
        tail_side: 2.75,
        ear_back: if bunny { 1.62 } else { 0.22 },
        ear_out: if bunny { 0. } else { 0.12 },
        paw: paws((4., 12.), (4., -6.), (6., 9.)),
        ..stand(bunny)
    }
}
pub fn gallop(bunny: bool, phase: f32) -> Key {
    let base = stand(bunny);
    // One is fully stretched and zero is tucked.
    let open = 0.5 + 0.5 * phase.cos();
    let e = smooth(open);
    let air = (phase * 2. - 0.7).cos().max(0.);
    let mut k = Key {
        hip_y: 25. - 6.5 * e,
        hip_z: -11. - 7. * e,
        chest_y: 20. + 11.5 * e,
        chest_z: 5. + 8.5 * e,
        arch: 5. * (1. - e) - 1.5 * e,
        neck_y: 19. - 3. * e,
        neck_z: 11. + 2.5 * e,
        nod: 0.06 - 0.26 * e,
        tail_up: 0.5 - 0.25 * e,
        tail_curl: 0.35 + 0.35 * phase.sin(),
        ear_back: if bunny {
            0.25 + 0.95 * e
        } else {
            0.1 + 0.32 * e
        },
        lift: 5.5 * air,
        ..base
    };
    for i in 0..4 {
        // The far side trails a little so the pairs never look glued.
        let lag = if i % 2 == 0 { 0.32 } else { 0. };
        let o = 0.5 + 0.5 * (phase - lag).cos();
        let sw = (phase - lag).sin();
        k.paw[i] = if i < 2 {
            V(
                k.paw[i].0,
                4.5 + 13. * o * o + 5. * (-sw).max(0.),
                -4. + 47. * o,
            )
        } else {
            V(
                k.paw[i].0,
                4.5 + 5. * o * o + 5. * sw.max(0.),
                -4. - 37. * o,
            )
        };
    }
    k
}
pub fn walk(bunny: bool, phase: f32) -> Key {
    if bunny {
        // Bunnies hop at every speed, just with a smaller stride.
        return stand(true).mix(gallop(true, phase), 0.6);
    }
    let mut k = stand(false);
    k.hip_y += 0.8 * (phase * 2.).sin();
    k.chest_y -= 0.8 * (phase * 2.).sin();
    k.lean = 0.05 * phase.sin();
    k.nod += 0.04 * (phase * 2.).cos();
    k.tail_side = 0.18 * phase.sin();
    for (i, off) in [(FL, 0.), (BR, 0.25), (FR, 0.5), (BL, 0.75)] {
        let a = phase + off * TAU;
        k.paw[i].2 += 8. * a.cos();
        k.paw[i].1 += 6. * (-a.sin()).max(0.);
    }
    k
}

/// Ease along a list of `(time, value)` stops.
pub fn track(t: f32, stops: &[(f32, f32)]) -> f32 {
    for w in stops.windows(2) {
        if t < w[1].0 {
            return w[0].1 + (w[1].1 - w[0].1) * smooth((t - w[0].0) / (w[1].0 - w[0].0));
        }
    }
    stops.last().unwrap().1
}

/// The same random number between 0 and 1 for the same moment.
fn chance(cell: f32, salt: f32) -> f32 {
    ((cell * 12.9898 + salt * 78.233).sin() * 43758.547).rem_euclid(1.)
}
/// A small bump that comes once in every `every` seconds, never at the same
/// point twice. Returns its strength and which one it is.
pub fn now_and_then(t: f32, every: f32, length: f32, salt: f32) -> (f32, f32) {
    let cell = (t / every).floor();
    let start = (0.1 + 0.75 * chance(cell, salt)) * (every - length);
    let u = (t - cell * every - start) / length;
    let bump = if (0. ..1.).contains(&u) {
        (u * PI).sin()
    } else {
        0.
    };
    (bump, cell)
}
/// Eyelids of a pet that is awake. Every fourth blink or so is a double one.
pub fn blink(t: f32) -> f32 {
    let (one, cell) = now_and_then(t, 3.7, 0.17, 1.);
    let again = if chance(cell, 2.) < 0.27 {
        now_and_then(t - 0.26, 3.7, 0.17, 1.).0
    } else {
        0.
    };
    smooth(one.max(again) * 1.7)
}
/// Quick flicks of one ear, now left and now right.
pub fn flick(t: f32) -> (f32, f32) {
    let (up, cell) = now_and_then(t, 5.3, 0.42, 3.);
    let v = up * (0.6 + 0.4 * (t * 52.).cos());
    if chance(cell, 4.) < 0.5 {
        (v, 0.)
    } else {
        (0., v)
    }
}

/// The pose without what is left of the last one.
pub fn plain(pet: usize, a: &Act) -> Key {
    match dog::breed(pet) {
        Some(b) => dog::pose(b, a),
        None => pose(pet, a),
    }
}
/// How far the head turns toward something at this angle from the nose. Right
/// behind the pet there is no better side, so it looks ahead.
pub fn glance(to: f32) -> f32 {
    let to = (to + PI).rem_euclid(TAU) - PI;
    to.clamp(-0.85, 0.85) * (1. - smooth((to.abs() - 2.2) / 0.9))
}
fn pose(pet: usize, a: &Act) -> Key {
    let bunny = bunny(pet);
    let still = 1. - a.run.max(a.walk);
    let mut k = stand(bunny);
    let breath = (a.t * 2.6).sin();
    k.chest_y += breath * 0.35 * still;
    k.neck_y += breath * 0.45 * still;
    k.tail_side += (a.t * 1.7).sin() * 0.28 * still;
    if a.walk > 0. {
        k = k.mix(walk(bunny, a.phase), a.walk);
    }
    if a.run > 0. {
        k = k.mix(gallop(bunny, a.phase), a.run);
    }
    if a.sit > 0. {
        let mut s = sit(bunny);
        s.chest_y += breath * 0.5;
        // Some tails are never quite at rest.
        let (rate, far) = match pet {
            1 => (1.2, 0.16),
            2 | 5 => (3.1, 0.3),
            _ => (1.9, 0.2),
        };
        s.tail_side += (a.t * rate).sin() * far;
        if bunny {
            s.ear_out += 0.05 * (a.t * 9.).sin() * (a.t * 1.3).sin().max(0.);
        }
        k = k.mix(s, a.sit);
    }
    // Look toward the pointer with the head first.
    let to = a.ball.0.atan2(a.ball.1) - a.yaw;
    let near = (a.ball.0.hypot(a.ball.1) - 18.).clamp(0., 24.) / 24.;
    let look = (1. - a.lie) * (1. - a.wash) * near;
    k.turn += glance(to) * look;
    k.nod += 0.10 * look * still;

    // Signs of life while it is awake.
    let awake = (1. - a.doze) * (1. - a.lie);
    if awake > 0.05 && a.tumble <= 0. {
        k.lid = k.lid.max(blink(a.t) * smooth(awake * 3.));
        let (l, r) = flick(a.t);
        let far = if bunny { 0.42 } else { 0.55 } * awake;
        k.ear_l += l * far;
        k.ear_r += r * far;
        // Both ears turn to something new for a moment.
        k.perk += 0.32 * now_and_then(a.t, 7.9, 1.3, 5.).0.powf(0.4) * awake * still;
    }
    if a.curious > 0. {
        let side = (-4. * a.yaw.sin()).clamp(-1., 1.);
        k.lean += side * 0.27 * a.curious * (1. - 0.5 * a.run);
        k.neck_y += 1.6 * a.curious;
        k.nod -= 0.04 * a.curious;
        k.ear_back -= 0.10 * a.curious;
        k.perk += 0.4 * a.curious;
    }
    if a.typing > 0. {
        // The eyes go back and forth with the lines.
        k.turn += 0.20 * (a.t * 1.9).sin() * a.typing;
        k.nod += (0.10 + 0.05 * (a.t * 8.3).sin() * (a.t * 1.1).sin().max(0.)) * a.typing;
        k.perk += 0.35 * a.typing;
        k.tail_up += 0.12 * (a.t * 2.4).sin() * a.typing;
    }

    if a.scratch > 0. && bunny {
        // Bunnies thump. Up slowly and down hard, with the ears on alert.
        let u = (a.t * 2.3).fract();
        let up = smooth(u / 0.55) * (1. - smooth((u - 0.72) / 0.1));
        let s = a.scratch;
        k.paw[BR] = k.paw[BR].mix(V(9.5, 4. + 11. * up, 6. + 3. * up), s);
        k.lean += 0.10 * up * s;
        k.ear_back -= 0.12 * s;
        k.ear_out -= 0.10 * s;
        k.perk += 0.5 * s;
        k.neck_y += 2.5 * s;
        k.lift += 0.9 * smooth((u - 0.8) / 0.04) * (1. - smooth((u - 0.86) / 0.1)) * s;
    } else if a.scratch > 0. {
        // A hind foot drums behind the ear.
        let beat = (a.t * 27.).sin();
        k.paw[BR] = k.paw[BR].mix(V(21., 42. + 3.5 * beat, 6. + 3.5 * beat), a.scratch);
        k.lean += (0.30 + 0.03 * beat) * a.scratch;
        k.nod += 0.12 * a.scratch;
        k.lid = k.lid.max(a.scratch);
    }
    if a.yawn > 0. {
        k.nod -= 0.26 * a.yawn;
        k.neck_y += 1.5 * a.yawn;
        k.ear_back += 0.3 * a.yawn;
        k.lid = k.lid.max(a.yawn);
    }
    if a.wash > 0. && bunny {
        // Both paws rub the cheeks in circles. Then one ear hangs down and
        // slides through them.
        let ear = smooth(((a.t * 1.7).sin() + 0.1) * 2.2);
        for (i, sign) in [(FL, -1.), (FR, 1.)] {
            let c = a.t * 10.5 + i as f32 * 0.5;
            let face = V(
                sign * (10.5 + 1.6 * c.cos()),
                47.5 + 4.6 * c.sin(),
                25.5 - 0.6 * c.sin(),
            );
            let slide = 4. * (a.t * 7. + 0.5 * sign).sin();
            let hold = V(-21. + sign * 5.5, 50. + sign * 4. + slide, 14.);
            k.paw[i] = k.paw[i].mix(face.mix(hold, ear), a.wash);
        }
        k.nod += (0.12 + 0.05 * (a.t * 10.5).sin()) * a.wash;
        k.lean += 0.20 * ear * a.wash;
        k.turn -= 0.12 * ear * a.wash;
        k.flop += ear * a.wash;
        k.lid = k.lid.max(a.wash);
    } else if a.wash > 0. {
        // Lick the raised paw, then rub it over the cheek.
        let beat = (a.t * 9.5).sin();
        k.paw[FR] = k.paw[FR].mix(V(6.4, 47.5 + 4.2 * beat, 24.5 + 1.2 * beat), a.wash);
        k.nod += (0.20 + 0.09 * beat) * a.wash;
        k.lean -= 0.12 * a.wash;
        k.turn += 0.16 * a.wash;
        k.lid = k.lid.max(a.wash);
    }
    if a.lie > 0. {
        let mut l = loaf(bunny);
        let b = (a.t * 1.75).sin();
        l.hip_y += b * 0.5;
        l.chest_y += b * 0.65;
        l.neck_y += b * 0.35;
        if !bunny {
            l.turn = 0.18;
        }
        k = k.mix(l, a.lie);
    }
    k.lid = k.lid.max(a.doze);

    trick(&mut k, bunny, a);
    let grip = smooth((a.brake - 0.25) * 2.);
    if grip > 0. {
        // Heels in, weight back.
        let b = grip * (1. - a.drag);
        k.hip_y -= 6. * b;
        k.chest_y += 2. * b;
        k.chest_z -= 4. * b;
        k.neck_z -= 2.5 * b;
        k.nod -= 0.12 * b;
        for i in [FL, FR] {
            k.paw[i] = k.paw[i].mix(V(k.paw[i].0, 4.2, 26.), b);
        }
        for i in [BL, BR] {
            k.paw[i] = k.paw[i].mix(V(k.paw[i].0, 4., 2.), b);
        }
    }
    if a.love > 0. {
        // Purring lifts the chin and shakes the whole pet a little.
        k.nod -= 0.10 * a.love;
        k.lean += 0.11 * (a.t * 3.2).sin() * a.love;
        k.tail_up += 0.3 * a.love;
        k.lift += 0.35 * (a.t * 60.).sin() * a.love;
    }
    if a.meow > 0. {
        let m = track(1.3 - a.meow, &[(0., 0.), (0.12, 1.), (1.05, 1.), (1.3, 0.)]);
        k.nod -= 0.26 * m;
        k.neck_y += 2. * m;
        k.neck_z += 1.5 * m;
        k.lid *= 1. - m;
    }
    if a.drag > 0.01 {
        // Low in front with both paws on the load, while the back legs work.
        let mut d = k.mix(gallop(bunny, a.phase), 0.);
        d.chest_y = 15.5;
        d.chest_z = 9.;
        d.hip_y = 25. + 0.8 * (a.phase * 2.).sin();
        d.hip_z = -14.;
        d.arch = -1.;
        d.neck_y = 18.;
        d.neck_z = 9.;
        d.nod = -0.04;
        d.tail_up = 0.9;
        d.tail_curl = 0.5;
        d.lift = 0.;
        for (i, x) in [(FL, -6.2), (FR, 6.2)] {
            d.paw[i] = V(x, 5.2, 31. + (a.phase + x).sin());
        }
        let go = a.run.max(a.walk);
        for (i, off) in [(BL, 0.), (BR, PI)] {
            let p = a.phase + off;
            d.paw[i] = V(
                d.paw[i].0,
                4.2 + 6. * (-p.sin()).max(0.) * go,
                -17. + 11. * p.cos() * go,
            );
        }
        k = k.mix(d, a.drag);
    }
    if a.curl > 0. {
        // A furry ball. It turns around its own middle in `build`.
        let c = Key {
            hip_y: 15.5,
            hip_z: -5.5,
            chest_y: 18.,
            chest_z: 5.5,
            arch: 6.,
            neck_y: 3.,
            neck_z: 9.5,
            nod: 0.75,
            turn: 0.,
            lean: 0.,
            tail_up: 0.1,
            tail_curl: 0.,
            tail_side: 2.7,
            ear_back: if bunny { 1.6 } else { 0.7 },
            lift: 0.,
            paw: [
                V(-5., 9., 13.),
                V(5., 9., 13.),
                V(-8., 7., 5.),
                V(8., 7., 5.),
            ],
            ..k
        };
        k = k.mix(c, a.curl);
    }

    if (a.tap < TAP || a.hold) && a.both {
        // Up on the hind legs, then both paws come down at once.
        let t = if a.hold { a.tap.min(0.24) } else { a.tap };
        let up = track(t, &[(0., 0.), (0.11, 1.), (0.18, 0.), (TAP, 0.)]);
        let slam = track(t, &[(0.11, 0.), (0.18, 1.), (0.28, 1.), (TAP, 0.)]);
        for (i, sign) in [(FL, -1.), (FR, 1.)] {
            let goal = reach(a, sign, 31.);
            k.paw[i] = k.paw[i].mix(V(sign * 30., 58., 12.), up).mix(goal, slam);
        }
        k.chest_y += 15. * up - 5. * slam;
        k.chest_z += -8. * up + 4. * slam;
        k.hip_y -= 4. * up;
        k.nod += 0.16 * slam - 0.12 * up;
        k.lid *= 1. - up.max(slam);
    } else {
        // The last paw finishes its swing while the next one strikes.
        if a.past < TAP {
            swat(&mut k, bunny, a, !a.left, a.past);
        }
        if a.tap < TAP || a.hold {
            let t = if a.hold { a.tap.min(0.2) } else { a.tap };
            swat(&mut k, bunny, a, a.left, t);
        }
    }
    if a.startle < 0.3 {
        let up = (a.startle / 0.3 * PI).sin();
        k.lift += 11. * up;
        k.arch += 5. * up;
        k.lid *= 1. - up;
    }
    if a.tumble > 0. {
        // Spin on the spot, drop with all four feet in the air, then roll
        // back up.
        let t = 1. - a.tumble;
        let turns = track(t, &[(0., 0.), (0.34, 1.)]);
        let over = track(t, &[(0.28, 0.), (0.4, 1.), (0.86, 1.), (1., 0.)]);
        k = k.mix(loaf(bunny), over * 0.7);
        k.twist = TAU * 2. * turns;
        k.lean += 0.22 * (turns * PI).sin();
        k.roll = over * PI * 0.94;
        // Stretched out with the face up, so the eyes show.
        k.turn *= 1. - over;
        k.neck_y += (2. - k.neck_y) * over;
        k.neck_z += (21. - k.neck_z) * over;
        k.nod += (0.95 - k.nod) * over;
        k.tail_up += (0. - k.tail_up) * over;
        k.tail_side *= 1. - over;
        for i in 0..4 {
            // Knocked out, so the feet only twitch.
            let w = (a.t * 9. + i as f32 * 1.9).sin();
            let z = if i < 2 { 14. } else { -12. };
            let up = V(
                if i % 2 == 0 { -7. } else { 7. },
                -9. + 0.9 * w,
                z + 0.9 * w,
            );
            k.paw[i] = k.paw[i].mix(up, over);
        }
        k.lid = 0.;
        k.tail_side = 0.4 * (a.t * 6.).sin() * (1. - over);
    } else if a.dizzy > 0. {
        // The head keeps circling after it gets up.
        k.lean += 0.24 * (a.t * 7.).sin() * a.dizzy;
        k.nod += 0.12 * (a.t * 7.).cos() * a.dizzy;
        k.twist += 0.10 * (a.t * 5.).sin() * a.dizzy;
    }
    k
}

/// The turn of a pet that rolls. It counts in full before the pet is all
/// curled up, so that half a turn always looks the same from both sides.
pub fn rolled(a: &Act) -> f32 {
    a.spin * (a.curl * 1.7).min(1.)
}

/// One slap at the toy, `t` seconds after the click.
fn swat(k: &mut Key, bunny: bool, a: &Act, left: bool, t: f32) {
    let (i, sign) = if left { (FL, -1.) } else { (FR, 1.) };
    let raise = track(t, &[(0., 0.), (0.09, 1.), (0.15, 0.), (TAP, 0.)]);
    let strike = track(t, &[(0.09, 0.), (0.15, 1.), (0.25, 1.), (TAP, 0.)]);
    // The strike lands on the pointer when it is within reach.
    let goal = reach(a, sign, 31.);
    k.paw[i] = k.paw[i]
        .mix(V(sign * 34., 49., if bunny { 13. } else { 19. }), raise)
        .mix(goal, strike);
    k.lean += sign * (0.13 * raise - 0.10 * strike);
    k.chest_y += 11. * raise - 3.5 * strike;
    k.hip_y -= 3. * raise;
    k.chest_z += -6. * raise + 3. * strike;
    k.nod += 0.16 * strike - 0.1 * raise;
    k.ear_back += if bunny { -0.1 * strike } else { 0.18 * strike };
    k.lid *= 1. - raise.max(strike);
}

/// A paw print on the toy, or as far toward it as the leg goes.
pub fn reach(a: &Act, sign: f32, most: f32) -> V {
    let goal = Rot::y(a.yaw).inv(V(a.ball.0, 0., a.ball.1));
    let from = V(sign * 6., 0., 7.);
    let d = goal - from;
    let mut goal = from + d * (most / d.len().max(most));
    goal.1 = 4.5;
    goal
}

fn trick(k: &mut Key, bunny: bool, a: &Act) {
    match a.antic {
        Antic::Push => {
            for (i, start) in NUDGES.into_iter().enumerate() {
                // The paw slides out low, touches and comes back.
                let sign = if i == 0 { -1. } else { 1. };
                let s = track(
                    a.at - start,
                    &[(-0.24, 0.), (0.12, 1.), (0.26, 1.), (0.55, 0.)],
                );
                let mut goal = reach(a, sign, 34.);
                goal.1 += 5. * (s * PI).sin();
                k.paw[i] = k.paw[i].mix(goal, s);
                k.chest_y -= 3. * s;
                k.chest_z += 4. * s;
                k.nod += 0.12 * s;
                k.lean -= sign * 0.08 * s;
            }
            k.ear_back -= 0.05;
            k.tail_side += 0.35 * (a.at * 5.).sin();
        }
        Antic::Pounce => {
            let crouch = track(a.at, &[(0., 0.), (0.25, 1.), (0.78, 1.), (0.86, 0.)]);
            let land = track(a.at, &[(0.96, 0.), (1.05, 1.), (1.45, 1.), (1.85, 0.)]);
            let fly = ((a.at - 0.8) / 0.24).clamp(0., 1.);
            let wiggle = (a.at * 25.).sin() * crouch;
            k.twist += 0.11 * wiggle;
            k.turn -= 0.11 * wiggle;
            k.tail_side += 0.7 * (a.at * 12.).sin() * crouch;
            k.lift += 15. * (fly * PI).sin();
            let low = Key {
                chest_y: 13.5,
                chest_z: 9.,
                hip_y: 24.,
                neck_y: 15.,
                neck_z: 11.,
                nod: -0.1,
                tail_up: 0.75,
                ear_back: if bunny { 0.5 } else { 0.12 },
                ..*k
            };
            *k = k.mix(low, crouch.max(land * 0.8));
            for (i, sign) in [(FL, -1.), (FR, 1.)] {
                let air = V(sign * 8., 20., 32.);
                k.paw[i] = k.paw[i].mix(air, (fly * PI).sin());
                k.paw[i] = k.paw[i].mix(reach(a, sign, 31.), land);
            }
            for i in [BL, BR] {
                k.paw[i] = k.paw[i].mix(V(k.paw[i].0, 10., -30.), (fly * PI).sin());
            }
        }
        Antic::Stretch if bunny => {
            // Up on the toes to look around, like on a meadow.
            let s = track(a.at, &[(0., 0.), (0.4, 1.), (1.3, 1.), (1.65, 0.)]);
            let look = track(
                a.at,
                &[(0.35, 0.), (0.6, 1.), (0.8, 1.), (1.1, -1.), (1.4, 0.)],
            );
            let tall = Key {
                hip_y: 18.,
                hip_z: -5.,
                chest_y: 43.,
                chest_z: 0.,
                arch: -1.,
                neck_y: 21.,
                neck_z: 5.,
                nod: -0.12,
                turn: 0.75 * look,
                ear_back: -0.08,
                ear_out: -0.06,
                perk: 0.5,
                lid: 0.,
                paw: [
                    V(-5.5, 36., 14.),
                    V(5.5, 34.5, 15.),
                    V(-8.5, 4., 0.),
                    V(8.5, 4., 0.),
                ],
                ..*k
            };
            *k = k.mix(tall, s);
        }
        Antic::Stretch => {
            let s = track(a.at, &[(0., 0.), (0.45, 1.), (1.2, 1.), (1.65, 0.)]);
            let bow = Key {
                chest_y: 12.5,
                chest_z: 8.,
                hip_y: 28.,
                hip_z: -15.,
                arch: -3.,
                neck_y: 17.5,
                neck_z: 10.,
                nod: -0.24,
                turn: 0.,
                tail_up: 1.15,
                tail_curl: 0.5,
                tail_side: 0.12 * (a.at * 14.).sin(),
                ear_back: 0.3,
                lid: 1.,
                paw: paws((4.2, 33.), (4.2, -17.), (7.5, 8.)),
                ..*k
            };
            *k = k.mix(bow, s);
        }
        _ => {}
    }
}

pub const HEAD: u8 = 1;
const LEG: u8 = 2;
pub const TAIL: u8 = 6;

/// Build the figure. The result can be rendered at any size.
pub fn build(s: Settings, a: &Act) -> (Scene, Look) {
    let bunny = bunny(s.pet);
    let breed = dog::breed(s.pet);
    let mut k = plain(s.pet, a).plus(a.slip, 1.);
    for v in [&mut k.lid, &mut k.jaw, &mut k.tongue] {
        *v = v.max(0.);
    }
    let mut sc = Scene::default();
    sc.blobs.reserve(320);
    // Rolling happens around the middle of the body, not around the feet.
    let mid = 14. + 5. * a.curl;
    let middle = mid;
    let root = Frame3 {
        o: V(0., k.lift + mid, 0.),
        m: Rot::y(a.yaw + k.twist)
            .then(Rot::x(if breed.is_some() { 0. } else { rolled(a) }))
            .then(Rot::z(k.roll)),
    }
    .sub(V(0., -mid, 0.), Rot::ID);

    // A bowed back bends to one side, with both ends on the other.
    let hip = V(-k.bow * 0.5, k.hip_y, k.hip_z);
    let chest = V(-k.bow * 0.5, k.chest_y, k.chest_z);
    let mid = hip.mix(chest, 0.5) + V(k.bow * 1.6, k.arch, 0.);
    let along = |t: f32| {
        let (p, q) = (hip.mix(mid, t), mid.mix(chest, t));
        (p.mix(q, t), (q - p).unit())
    };
    let spine = |t: f32| {
        let (at, z) = along(t);
        let x = V(0., 1., 0.).cross(z).unit();
        root.sub(at, Rot(x, z.cross(x), z))
    };
    let (r_hip, r_mid, r_chest) = match breed {
        Some(b) => b.body,
        None if bunny => (18., 16.6, 13.4),
        None => (16.6, 15.4, 14.6),
    };
    for i in 0..=8 {
        let t = i as f32 / 8.;
        let r = if t < 0.5 {
            r_hip + (r_mid - r_hip) * smooth(t * 2.)
        } else {
            r_mid + (r_chest - r_mid) * smooth(t * 2. - 1.)
        };
        let b = sc.blob(spine(t), V(0., 0., 0.), V(r, r, r), Mat::Body, 0);
        b.rest = V(0., 0., -15. + 27. * t);
    }

    let h = Frame3 {
        o: root.at(chest + V(-k.bow * 0.5, k.neck_y, k.neck_z)),
        m: root
            .m
            .then(Rot::y(k.turn))
            .then(Rot::x(k.nod))
            .then(Rot::z(-k.lean)),
    };
    // Neck and the fluffy ruff in front of it.
    let neck = spine(1.);
    for t in [0.3, 0.55] {
        let c = neck.o.mix(h.o, t);
        let r = if bunny { 11. } else { 12. - t * 2. };
        sc.blobs.push(Blob {
            c,
            m: neck.m,
            r: V(r, r, r),
            rest: V(0., 0., 14. + 3. * t),
            scale: V(1., 1., 1.),
            mat: Mat::Body,
            group: 0,
            keep: None,
        });
    }
    if !bunny {
        let big = breed.map_or(1., |b| b.ruff);
        let r = V(9.5, 9., 8.) * big;
        let ruff = sc.blob(neck, V(0., -2., 6.5), r, Mat::Body, 0);
        ruff.rest = V(0., -3., 17.);
    }

    // Head.
    let first = sc.blobs.len();
    let covered = s.hat == 1 || s.hat == 4;
    let cheeks = s.hat != 1;
    if let Some(b) = breed {
        dog::head(&mut sc, h, b, &k, a, covered);
    } else if bunny {
        sc.blob(h, V(0., 0., 0.), V(19.4, 17.8, 17.8), Mat::Head, HEAD);
        sc.blob(h, V(0., -5.8, 5.), V(17., 10.4, 13.6), Mat::Head, HEAD);
    } else {
        sc.blob(h, V(0., 0., 0.), V(20.6, 17.4, 17.6), Mat::Head, HEAD);
        sc.blob(h, V(0., -5., 2.), V(19.4, 11.4, 15.2), Mat::Head, HEAD);
        sc.blob(h, V(0., -6.6, 11.), V(8.4, 5.8, 7.4), Mat::Head, HEAD);
        for sign in [-1., 1.].into_iter().filter(|_| cheeks) {
            // Longhair cheeks end in two soft points.
            sc.rod(
                h,
                V(sign * 14., -5., 1.),
                V(sign * 22.6, -9., -1.),
                6.2,
                1.3,
                Mat::Head,
                HEAD,
            );
            sc.rod(
                h,
                V(sign * 11., -8., 2.),
                V(sign * 17.8, -15.4, 0.),
                6.,
                1.2,
                Mat::Head,
                HEAD,
            );
        }
    }
    if !covered && breed.is_none() {
        for sign in [-1., 1.] {
            ear(&mut sc, h, sign, bunny, a.curl, &k);
        }
    }

    wear::hat(&mut sc, s.hat, h, a);
    // The highest point on the page, so that nothing is drawn through it.
    let (st, ct) = TILT.sin_cos();
    let up = |v: V| v.1 * ct - v.2 * st;
    let crown = sc.blobs[first..].iter().map(|b| {
        let r = V(b.m.0 .1, b.m.1 .1, b.m.2 .1) * ct - V(b.m.0 .2, b.m.1 .2, b.m.2 .2) * st;
        up(b.c) + V(r.0 * b.r.0, r.1 * b.r.1, r.2 * b.r.2).len()
    });
    let crown = crown.fold(f32::MIN, f32::max);

    if a.curl > 0.05 && breed.is_none() {
        // Fur closes over the belly and the collar, so it rolls like a ball.
        let r = 19.5 * smooth(a.curl);
        let ball = sc.blob(root, V(0., middle, 0.), V(r, r, r), Mat::Body, 0);
        ball.rest = V(0., 3., -8.);
        ball.scale = V(0.5, 0.4, 0.85);
    }

    // Legs. Fronts hang from the shoulders and backs from the hips.
    for i in 0..4 {
        let front = i < 2;
        let sign = if i % 2 == 0 { -1. } else { 1. };
        let socket = if front {
            root.local(spine(0.92).at(V(sign * 6.4, -3., 0.)))
        } else {
            root.local(spine(0.04).at(V(sign * 7.4, -2., 0.)))
        };
        let paw = k.paw[i];
        let span = paw - socket;
        let slack = (24. - span.len()).max(0.);
        let bend = V(sign * 0.25, 0.1, if front { -0.5 } else { 0.75 }) * slack;
        let knee = socket.mix(paw, 0.5) + bend;
        let (r0, r1) = match (front, bunny) {
            (true, false) => (6.8, 5.5),
            (true, true) => (6.4, 5.4),
            (false, false) => (10.2, 5.6),
            (false, true) => (11., 5.8),
        };
        let group = LEG + i as u8;
        let mat = Mat::Leg { front };
        for j in 0..=10 {
            let t = j as f32 / 10.;
            let c = socket.mix(knee, t).mix(knee.mix(paw, t), t);
            let r = r0 + (r1 - r0) * smooth(t * 1.25);
            let b = sc.blob(root, c, V(r, r, r), mat, if t < 0.45 { 0 } else { group });
            // Leg paint uses the height along the limb.
            b.rest = V(0., 1. - t, 0.);
            b.scale = V(1., 1. / 24., 1.);
        }
        let toe = sc.blob(root, paw + V(0., -0.5, 1.8), V(5.8, 4.5, 6.6), mat, group);
        toe.rest = V(0., -9., 0.);
    }

    let (base, hips) = (root.sub(hip, Rot::ID), spine(0.));
    match breed {
        Some(b) => dog::tail(&mut sc, base, hips, b, a, &k),
        None => tail(&mut sc, base, hips, bunny, a, &k),
    }
    wear::collar(&mut sc, s, root, neck.o, h, a);
    (
        sc,
        Look {
            pet: s.pet,
            lid: k.lid,
            mouth: if a.tumble > 0.14 && a.tumble < 0.66 {
                1.
            } else {
                let bow = if a.antic == Antic::Stretch {
                    track(a.at, &[(0.4, 0.), (0.7, 1.), (1.1, 1.), (1.3, 0.)])
                } else {
                    0.
                };
                let say = match a.say {
                    _ if !(0.2..1.22).contains(&a.meow) => 0.,
                    Say::Hush => 0.,
                    Say::Small => 0.7,
                    _ => 1.2,
                };
                (a.yawn * 1.2).max(bow).max(say)
            },
            happy: a
                .love
                .max(if breed.is_none() && a.meow > 0.2 && a.meow < 1.22 {
                    1.
                } else {
                    0.
                }),
            dizzy: a.dizzy,
            spin: a.t * 7.,
            sniff: if bunny {
                0.35 * (a.t * 17.).sin() * (a.t * 0.9).sin().max(0.) * (1. - a.lie)
            } else {
                0.
            },
            head: h,
            crown,
        },
    )
}

fn ear(sc: &mut Scene, h: Frame3, sign: f32, bunny: bool, curl: f32, k: &Key) {
    // Tucked in while it rolls, or the ball would have a spike.
    let tuck = 1. - 0.45 * curl;
    let (at, len, turn) = if bunny {
        (
            V(sign * 7.6, 12.6, -2.),
            29. * tuck,
            // The left one can hang down next to the face.
            Rot::z(-sign * (0.10 + k.ear_out) + if sign < 0. { 1.75 * k.flop } else { 0. }),
        )
    } else {
        (
            V(sign * 10.6, 9., -1.),
            19. * tuck,
            Rot::z(-sign * (0.24 + k.ear_out)),
        )
    };
    let f = h.sub(
        at,
        Rot::x(-k.ear_back - if sign < 0. { k.ear_l } else { k.ear_r })
            .then(turn)
            .then(Rot::y(
                sign * if bunny { 0.22 } else { 0.42 } * (1. - k.perk),
            )),
    );
    let n = if bunny { 26 } else { 24 };
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let w = if bunny {
            1.6 + 5.2 * (PI * (0.13 + 0.80 * t)).sin().powf(0.8)
        } else {
            1.35 + 7.9 * (1. - t).powf(0.88)
        };
        // A little lengthwise curve keeps the ear lively.
        let bend = if bunny { -2.4 * t * t } else { 1.2 * t };
        // Cat ears are cupped cones, so they stay solid from the side.
        let depth = if bunny { 2.7 - t } else { 1.3 + 4.6 * (1. - t) };
        let b = sc.blob(
            f,
            V(0., len * t, bend - depth * 0.4),
            V(w, w.min(2.8), depth),
            Mat::Ear { left: sign < 0. },
            HEAD,
        );
        // Painted in unit coordinates, across, along and front to back.
        b.rest = V(0., t, 0.);
        b.scale = V(1. / w, 1. / len, 1. / depth);
    }
}

fn tail(sc: &mut Scene, base: Frame3, hips: Frame3, bunny: bool, a: &Act, k: &Key) {
    if bunny {
        sc.ball(hips, V(0., 3.5, -17.6), 5.4, Mat::Tail, TAIL);
        return;
    }
    let mut at = base.local(hips.at(V(0., 5., -10.))) - V(0., 9. * a.lie.max(a.sit * 0.7), 0.);
    let n = 28;
    let step = 47. / n as f32;
    let floor = 1. - smooth(a.curl * 1.6);
    for i in 0..=n {
        let s = i as f32 / n as f32;
        let lift = k.tail_up + k.tail_curl * s * 1.6;
        let swing = k.tail_side * s.powf(0.62) + 0.12 * s * (a.t * 3.1 - s * 3.).sin();
        let dir = V(
            swing.sin() * lift.cos(),
            lift.sin(),
            -swing.cos() * lift.cos(),
        );
        // Bushy in the middle with a rounded dark tip.
        let r = 4. + 3.5 * (PI * (0.06 + 0.80 * s)).sin();
        let world = base.at(at);
        let ground = r * 0.8 - world.1;
        if ground > 0. {
            at = at + base.m.inv(V(0., ground * floor, 0.));
        }
        let z = dir * -1.;
        let x = V(0., 1., 0.).cross(z);
        let x = if x.len() < 0.2 {
            V(1., 0., 0.)
        } else {
            x.unit()
        };
        let f = base.sub(at, Rot(x, z.cross(x), z));
        let b = sc.blob(f, V(0., 0., 0.), V(r, r, r), Mat::Tail, TAIL);
        b.rest = V(0., 0., s);
        b.scale = V(1., 1., -1. / 47.);
        at = at + dir * step;
    }
}
