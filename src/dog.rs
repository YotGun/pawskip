//! Dogs. They answer to everything a cat answers to, in their own way.
use crate::{
    coat::{hyp, Eyes, Look, Mat, Wave},
    figure::*,
    model::{smooth, Say},
    rig::*,
};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq)]
enum Ears {
    /// Upright, with a rounded tip.
    Prick,
    /// Hanging down beside the cheeks.
    Drop,
}
#[derive(Clone, Copy, PartialEq)]
enum Tail {
    /// Bushy and carried over the back.
    Plume,
    /// Rolled up on the back.
    Curl,
    /// Strong and nearly straight.
    Otter,
    /// Long hair that hangs from it.
    Feather,
    /// Thin and up in the air.
    Whip,
    /// Next to nothing.
    Nub,
    Pom,
}
#[derive(Clone, Copy, PartialEq)]
enum Coat {
    White,
    Lab,
    Golden,
    Shiba,
    Corgi,
    Beagle,
    Spots,
    Curls,
}
struct Fur {
    base: u32,
    dark: u32,
    light: u32,
    white: u32,
    /// Inside of an upright ear, or all of a hanging one.
    ear: u32,
    nose: u32,
    iris: u32,
    /// The lids around the eye, and how much of it is pupil.
    ring: u32,
    pupil: f32,
    ink: u32,
    lip: u32,
}
pub struct Breed {
    coat: Coat,
    ears: Ears,
    ear: f32,
    tail: Tail,
    /// Longer legs, a longer back and a longer nose than most.
    tall: f32,
    long: f32,
    snout: f32,
    /// Radii of the hips, the waist and the chest.
    pub body: (f32, f32, f32),
    pub ruff: f32,
    /// Soft points on the cheeks.
    cheeks: bool,
    /// Sleeps rolled up with the nose under the tail.
    nest: bool,
    /// Would rather howl than bark.
    howls: bool,
    fur: Fur,
}

/// Its own group, so that a line sets the muzzle off from the face.
pub const SNOUT: u8 = 7;
/// How far below the rest of the muzzle the lower jaw is painted.
const JAW: f32 = 40.;
/// White fur where a contour runs over it.
const CREASE: u32 = 0xc5bbaf;
const TONGUE: u32 = 0xee8f98;
const MOUTH: u32 = 0x6e3238;

const BREEDS: [Breed; 8] = [
    // After a real one. The same white all over, pale blue eyes and a pink
    // nose with a dark rim.
    Breed {
        coat: Coat::White,
        ears: Ears::Prick,
        ear: 15.5,
        tail: Tail::Plume,
        tall: 2.5,
        long: 1.,
        snout: 4.8,
        body: (16.2, 15.2, 15.),
        ruff: 1.16,
        cheeks: true,
        nest: true,
        howls: true,
        fur: Fur {
            base: 0xfdfcfa,
            dark: 0xfdfcfa,
            light: 0xfdfcfa,
            white: 0xfdfcfa,
            ear: 0xe3b9a9,
            nose: 0xbd7b6f,
            iris: 0x8fc0ea,
            ring: 0xfdfcfa,
            pupil: 0.52,
            ink: 0x5d4a45,
            lip: 0x6d5550,
        },
    },
    // After a real one. Black with a white chest, freckled white toes, a
    // white stripe on the nose and ice blue eyes.
    Breed {
        coat: Coat::Lab,
        ears: Ears::Drop,
        ear: 19.,
        tail: Tail::Otter,
        tall: 3.5,
        long: 1.5,
        snout: 8.6,
        body: (15.2, 14.6, 15.),
        ruff: 0.96,
        cheeks: false,
        nest: false,
        howls: false,
        fur: Fur {
            base: 0x37343a,
            dark: 0x2c2a2f,
            light: 0x8f8a8c,
            white: 0xefe7db,
            ear: 0x2f2c32,
            nose: 0x1d1b1f,
            iris: 0xbcd9ee,
            ring: 0x37343a,
            pupil: 0.50,
            ink: 0x9c949d,
            lip: 0x1d1b1f,
        },
    },
    Breed {
        coat: Coat::Golden,
        ears: Ears::Drop,
        ear: 18.,
        tail: Tail::Feather,
        tall: 3.,
        long: 1.5,
        snout: 2.8,
        body: (16.4, 15.4, 15.4),
        ruff: 1.2,
        cheeks: true,
        nest: false,
        howls: false,
        fur: Fur {
            base: 0xe0ae66,
            dark: 0xc88c43,
            light: 0xf1d29b,
            white: 0xf6e2ba,
            ear: 0xcb9049,
            nose: 0x3a2b28,
            iris: 0x6b4426,
            ring: 0x5a3f2c,
            pupil: 0.70,
            ink: 0x5a3f2c,
            lip: 0x5a3f2c,
        },
    },
    Breed {
        coat: Coat::Shiba,
        ears: Ears::Prick,
        ear: 14.5,
        tail: Tail::Curl,
        tall: 1.5,
        long: 0.,
        snout: 0.,
        body: (15.4, 14.4, 14.6),
        ruff: 1.06,
        cheeks: true,
        nest: true,
        howls: false,
        fur: Fur {
            base: 0xdb8f4c,
            dark: 0xb96f34,
            light: 0xeab77e,
            white: 0xf8ecdb,
            ear: 0xf1cdb4,
            nose: 0x2f2624,
            iris: 0x4e3322,
            ring: 0x4e3322,
            pupil: 0.74,
            ink: 0x4a3429,
            lip: 0x4a3429,
        },
    },
    Breed {
        coat: Coat::Corgi,
        ears: Ears::Prick,
        ear: 22.,
        tail: Tail::Nub,
        tall: -3.,
        long: 4.,
        snout: 1.,
        body: (16.2, 15.4, 15.),
        ruff: 1.1,
        cheeks: true,
        nest: false,
        howls: false,
        fur: Fur {
            base: 0xe2a05a,
            dark: 0xc47e3b,
            light: 0xf0c48c,
            white: 0xf9f0e2,
            ear: 0xf0bfae,
            nose: 0x33292a,
            iris: 0x5b3a24,
            ring: 0x5b3a24,
            pupil: 0.72,
            ink: 0x4a3429,
            lip: 0x4a3429,
        },
    },
    Breed {
        coat: Coat::Beagle,
        ears: Ears::Drop,
        ear: 22.,
        tail: Tail::Whip,
        tall: 0.,
        long: 1.,
        snout: 1.5,
        body: (15.4, 14.6, 14.6),
        ruff: 0.94,
        cheeks: false,
        nest: false,
        howls: true,
        fur: Fur {
            base: 0xc98850,
            dark: 0x453c3d,
            light: 0xdda574,
            white: 0xf6ecdf,
            ear: 0xae6d3a,
            nose: 0x2c2527,
            iris: 0x5b3a24,
            ring: 0x53382a,
            pupil: 0.72,
            ink: 0x4a3429,
            lip: 0x4a3429,
        },
    },
    Breed {
        coat: Coat::Spots,
        ears: Ears::Drop,
        ear: 16.,
        tail: Tail::Whip,
        tall: 4.5,
        long: 1.,
        snout: 1.5,
        body: (14.6, 13.8, 14.4),
        ruff: 0.92,
        cheeks: false,
        nest: false,
        howls: false,
        fur: Fur {
            base: 0xeae5de,
            dark: 0x3b383d,
            light: 0xeae5de,
            white: 0xf8f4ee,
            ear: 0x3b383d,
            nose: 0x262428,
            iris: 0x7a5432,
            ring: 0x3b383d,
            pupil: 0.68,
            ink: 0x3b383d,
            lip: 0x3b383d,
        },
    },
    Breed {
        coat: Coat::Curls,
        ears: Ears::Drop,
        ear: 21.,
        tail: Tail::Pom,
        tall: 4.,
        long: 0.,
        snout: 1.5,
        body: (14.8, 13.4, 16.),
        ruff: 1.2,
        cheeks: false,
        nest: false,
        howls: false,
        fur: Fur {
            base: 0x966b56,
            dark: 0x815845,
            light: 0xab7f69,
            white: 0xb68d77,
            ear: 0x86604d,
            nose: 0x3a2826,
            iris: 0x33211b,
            ring: 0x54382d,
            pupil: 0.74,
            ink: 0x3c2721,
            lip: 0x3c2721,
        },
    },
];

pub fn breed(pet: usize) -> Option<&'static Breed> {
    BREEDS.get(pet.wrapping_sub(crate::model::WHITE_HUSKY))
}
/// Whether this word comes out as a howl.
pub fn howling(pet: usize, say: Say) -> bool {
    breed(pet).is_some_and(|b| say == Say::Note || say == Say::Meow && b.howls)
}

fn both(k: &mut Key, pair: [usize; 2], f: impl Fn(f32, V) -> V, t: f32) {
    for (i, sign) in pair.into_iter().zip([-1., 1.]) {
        k.paw[i] = k.paw[i].mix(f(sign, k.paw[i]), t);
    }
}

/// How hard the tail wants to wag, from asleep at 0 to overjoyed at 1.
pub fn joy(a: &Act) -> f32 {
    let play = match a.antic {
        Antic::Push | Antic::Pounce => 0.8,
        _ => 0.,
    };
    let calm = 0.22 + 0.25 * now_and_then(a.t, 6.1, 3., 8.).0;
    let word = if a.meow > 0. && a.say != Say::Hush {
        0.7
    } else {
        0.
    };
    let hold = 0.7 * a.hold as u8 as f32;
    let most = [
        a.love,
        a.belly,
        a.drag * 0.8,
        a.load * 0.6,
        a.dig * 0.7,
        hold,
    ];
    let most = most.into_iter().fold(calm, f32::max);
    let most = most
        .max(play)
        .max(word)
        .max(0.4 * a.walk)
        .max(0.6 * a.typing);
    most * (1. - a.doze) * (1. - a.lie) * (1. - a.curious)
}

pub fn pose(b: &Breed, a: &Act) -> Key {
    let moving = a.run.max(a.walk);
    let still = 1. - moving;
    let mut k = stand(false);
    k.neck_y = 23.;
    k.neck_z = 12.;
    let breath = (a.t * 2.9).sin();
    k.chest_y += breath * 0.4 * still;
    k.neck_y += breath * 0.45 * still;
    if a.walk > 0. {
        let mut w = walk(false, a.phase);
        // A trot with a bounce in it.
        w.lift += 1.3 * (a.phase * 2.).sin().max(0.);
        w.neck_y = 23.;
        k = k.mix(w, a.walk);
    }
    if a.run > 0. {
        k = k.mix(gallop(false, a.phase), a.run);
    }
    // Every breed stands on its own legs.
    let up = (1. - a.lie) * (1. - 0.75 * a.sit);
    k.hip_y += b.tall * up;
    k.chest_y += b.tall * up;
    k.hip_z -= b.long;
    k.chest_z += b.long * 0.6;
    both(&mut k, [FL, FR], |_, p| p + V(0., 0., b.long * 0.6), 1.);
    both(&mut k, [BL, BR], |_, p| p - V(0., 0., b.long), 1.);
    if a.sit > 0. {
        let mut s = sit(false);
        s.chest_y += breath * 0.5;
        k = k.mix(s, a.sit);
    }

    // The tail says it all.
    let (swing, joy) = a.wag;
    let (rise, bend) = match b.tail {
        Tail::Plume => (0.75, 0.85),
        Tail::Curl => (1.25, 1.7),
        Tail::Otter => (0.30, 0.25),
        Tail::Feather => (0.20, 0.55),
        Tail::Whip => (0.95, 0.30),
        Tail::Pom => (1.05, 0.10),
        Tail::Nub => (0.4, 0.),
    };
    k.tail_up = rise + 0.25 * joy - 0.35 * a.sit * (b.tail != Tail::Curl) as u8 as f32;
    k.tail_curl = bend * (1. - 0.45 * a.run);
    k.tail_up *= 1. - 0.4 * a.run;
    let beat = swing.sin();
    k.tail_side = beat * (0.18 + 0.75 * joy) * (1. - a.doze);
    // Some wag with everything they have.
    k.twist += 0.07 * beat * smooth((joy - 0.4) * 2.) * (1. - a.belly);
    k.turn -= 0.07 * beat * smooth((joy - 0.4) * 2.) * (1. - a.belly);

    let to = a.ball.0.atan2(a.ball.1) - a.yaw;
    let near = (a.ball.0.hypot(a.ball.1) - 18.).clamp(0., 24.) / 24.;
    let look = (1. - a.lie) * near;
    k.turn += glance(to) * look;
    k.nod += 0.08 * look * still;

    // Mouth open and tongue out, except for short moments of deep thought.
    let think = now_and_then(a.t, 8.3, 3.4, 6.).0.powf(0.3);
    let warm = (0.85 * (1. - think)).max(a.run).max(a.walk * 0.7);
    let pant = warm * (1. - smooth(a.doze * 1.8)) * (1. - a.lie) * (1. - a.curious);
    let puff = 0.5 + 0.5 * (a.t * 19.).sin();
    k.jaw = pant * (0.55 + 0.16 * puff);
    k.tongue = pant;

    let awake = (1. - a.doze) * (1. - a.lie);
    if awake > 0.05 && a.tumble <= 0. {
        k.lid = k.lid.max(blink(a.t) * smooth(awake * 3.));
        let (l, r) = flick(a.t);
        let far = if b.ears == Ears::Prick { 0.45 } else { 0.16 } * awake;
        k.ear_l += l * far;
        k.ear_r += r * far;
        k.perk += 0.32 * now_and_then(a.t, 7.9, 1.3, 5.).0.powf(0.4) * awake * still;
    }
    if b.ears == Ears::Drop {
        // Loose ears fly with every stride and every hop.
        let hop = if a.startle < 0.35 {
            (a.startle / 0.35 * PI).sin()
        } else {
            0.
        };
        let stride = 0.35 + 0.45 * (a.phase - 0.6).sin();
        k.ear_out += a.run * stride + a.walk * 0.10 * (a.phase * 2.).sin().abs() + 0.9 * hop;
    } else {
        k.ear_back += 0.22 * a.love + 0.10 * a.run;
    }

    if a.curious > 0. {
        // Points at the link, with one paw up and the tail straight out.
        let p = a.curious * (1. - a.run) * (1. - a.sit);
        k.neck_z += 4. * p;
        k.neck_y -= 2. * p;
        k.chest_z += 2. * p;
        k.nod -= 0.02 * p;
        k.paw[FR] = k.paw[FR].mix(V(6.6, 16., 15.), p);
        k.tail_up += (0.28 - k.tail_up) * p;
        k.tail_curl *= 1. - p;
        k.tail_side *= 1. - p;
        k.perk += 0.5 * a.curious;
        k.ear_back -= 0.08 * a.curious;
    }
    if a.typing > 0. {
        // Tilts its head one way and then the other, as if it could read.
        let side = ((a.t * 1.15).sin() * 5.).clamp(-1., 1.);
        k.lean += 0.32 * side * a.typing;
        k.nod += 0.05 * a.typing;
        k.perk += 0.45 * a.typing;
        k.tongue *= 1. - 0.8 * a.typing;
        k.jaw *= 1. - 0.8 * a.typing;
    }
    if a.load > 0. {
        // Begs until the computer is done, unless there is somewhere to go.
        let l = a.load * (1. - a.lie) * still;
        let paw = (a.t * 6.).sin();
        k = k.mix(
            Key {
                hip_y: 15.,
                hip_z: -7.,
                chest_y: 40.,
                chest_z: -2.5,
                neck_y: 22.,
                neck_z: 5.,
                nod: -0.2,
                paw: [
                    V(-6., 31. + 1.6 * paw, 15.),
                    V(6., 31. - 1.6 * paw, 15.),
                    V(-10., 4., 5.),
                    V(10., 4., 5.),
                ],
                ..k
            },
            l,
        );
    }
    if a.scratch > 0. {
        let beat = (a.t * 27.).sin();
        k.paw[BR] = k.paw[BR].mix(V(21., 38. + 3.5 * beat, 6. + 3.5 * beat), a.scratch);
        k.lean += (0.32 + 0.03 * beat) * a.scratch;
        k.nod += 0.10 * a.scratch;
        k.lid = k.lid.max(a.scratch * 0.8);
        k.ear_r += 0.25 * beat * a.scratch;
    }
    if a.wash > 0. {
        shake_off(&mut k, a.t, a.wash);
    }
    if a.yawn > 0. {
        k.nod -= 0.30 * a.yawn;
        k.neck_y += 1.5 * a.yawn;
        k.ear_back += 0.3 * a.yawn;
        k.lid = k.lid.max(a.yawn);
        k.jaw = k.jaw.max(1.5 * a.yawn);
        k.tongue = k.tongue.max(0.6 * a.yawn);
    }

    if a.settle > 0. && a.settle < 1. {
        // Once around on the spot before it lies down.
        let on = smooth(a.settle.min(1. - a.settle) * 5.);
        let p = a.settle * TAU * 2.;
        let mut s = walk(false, p);
        circle(&mut s, 0.55, 1.);
        s.lid = k.lid * 0.5;
        s.neck_y = 14.;
        s.nod = 0.2;
        k = k.mix(s, on);
        k.twist += TAU * smooth(a.settle);
    }
    if a.lie > 0. {
        let breath = (a.t * 1.75).sin();
        let mut l = if b.nest {
            // A ball with the nose under the tail.
            Key {
                hip_y: 15.5,
                hip_z: -7.,
                chest_y: 14.5,
                chest_z: 5.,
                arch: 1.,
                neck_y: 0.5,
                neck_z: 8.,
                nod: 0.12,
                turn: 1.05,
                bow: -9.,
                tail_up: -0.1,
                tail_curl: 0.,
                tail_side: 3.7,
                ear_back: 0.35,
                paw: [
                    V(3., 4., 14.),
                    V(11., 4., 11.),
                    V(-2., 4., -4.),
                    V(12., 4., -5.),
                ],
                ..stand(false)
            }
        } else {
            // Flat on the floor with the chin between the paws.
            Key {
                hip_y: 15.,
                hip_z: -11.,
                chest_y: 13.8,
                chest_z: 5.,
                arch: 0.5,
                neck_y: 1.2,
                neck_z: 14.,
                nod: 0.02,
                turn: 0.12,
                tail_up: -0.25,
                tail_curl: 0.,
                tail_side: 0.9,
                ear_back: 0.1,
                paw: paws((4., 27.), (4., -3.), (11., 14.)),
                ..stand(false)
            }
        };
        // It may still be turning while it goes down.
        l.twist = k.twist;
        l.hip_y += breath * 0.5;
        l.chest_y += breath * 0.6;
        l.neck_y += breath * 0.3;
        k = k.mix(l, a.lie);
    }
    k.lid = k.lid.max(a.doze);

    trick(&mut k, b, a);
    let grip = smooth((a.brake - 0.25) * 2.) * (1. - a.drag);
    if grip > 0. {
        k.hip_y -= 7. * grip;
        k.chest_y += 2. * grip;
        k.chest_z -= 4. * grip;
        k.neck_z -= 2.5 * grip;
        k.nod -= 0.14 * grip;
        k.ear_back -= 0.25 * grip;
        k.ear_out += 0.3 * grip;
        both(&mut k, [FL, FR], |s, _| V(s * 8.5, 4.2, 27.), grip);
        both(&mut k, [BL, BR], |s, _| V(s * 9., 4., 3.), grip);
    }
    if a.love > 0. {
        // Leans in, and one hind leg starts to drum by itself.
        let l = a.love * (1. - a.belly) * still;
        let drum = (a.t * 24.).sin();
        k.lean += 0.20 * l;
        k.nod -= 0.10 * l;
        k.hip_y -= 3. * l;
        k.paw[BR] = k.paw[BR].mix(V(15., 8. + 3.5 * drum, -3. + 5. * drum), l);
        k.jaw = k.jaw.max(0.7 * l);
        k.tongue = k.tongue.max(l);
    }
    if a.drag > 0.01 {
        // Carries it in the mouth, head high and proud of it.
        let d = Key {
            chest_y: 21.5 + b.tall,
            neck_y: -1.5 - b.tall * 0.8,
            neck_z: 12.,
            nod: 0.22,
            turn: k.turn * 0.4,
            jaw: 0.4,
            tongue: 0.,
            ..k
        };
        k = k.mix(d, a.drag);
    }
    if a.meow > 0. {
        speak(&mut k, b, a);
    }
    if a.dig > 0. {
        // Quick clicks. Both front paws go at it in turn.
        let d = a.dig * still;
        k = k.mix(
            Key {
                chest_y: 15.5,
                chest_z: 9.,
                hip_y: 26. + b.tall,
                neck_y: 11.,
                neck_z: 13.,
                nod: 0.24,
                tail_up: k.tail_up + 0.4,
                ..k
            },
            d,
        );
        for (i, sign, off) in [(FL, -1., 0.), (FR, 1., PI)] {
            let p = a.t * 24. + off;
            let goal = V(sign * 6.5, 5. + 9. * p.sin().max(0.), 19. + 13. * p.cos());
            k.paw[i] = k.paw[i].mix(goal, d);
        }
    }
    if a.tap < TAP || a.hold {
        let t = if a.hold { a.tap.min(0.24) } else { a.tap };
        if a.both {
            slam(&mut k, a, t);
        } else {
            chomp(&mut k, b, a, t);
        }
    }
    if a.curl > 0. {
        if a.aside {
            roll_over(&mut k, a);
        } else {
            // Round and round after its own tail.
            let mut c = gallop(false, a.spin.abs() * 2.);
            c.hip_y = 22. + b.tall;
            c.chest_y = 21. + b.tall;
            c.lift *= 0.5;
            circle(&mut c, 1., a.way);
            c.jaw = 0.6;
            c.tongue = 0.5;
            k = k.mix(c, a.curl);
            k.twist += rolled(a);
        }
    }
    if a.startle < 0.3 {
        let up = (a.startle / 0.3 * PI).sin();
        k.lift += 11. * up;
        k.arch += 3. * up;
        k.lid *= 1. - up;
    }
    if a.belly > 0. {
        belly_up(&mut k, a.belly, a.t);
    }
    if a.tumble > 0. {
        plop(&mut k, a);
    } else if a.dizzy > 0. {
        // Shakes it off, and that is that.
        shake_off(&mut k, a.t, smooth(a.dizzy * 1.6) * still);
    }
    k
}

/// Bends into a circle that follows the tail. `way` picks the side.
fn circle(k: &mut Key, much: f32, way: f32) {
    k.bow = -10. * way * much;
    k.turn = 1.25 * way * much;
    k.nod = 0.1;
    k.neck_y = 16.;
    k.neck_z = 9.;
    k.hip_z = -10.;
    k.chest_z = 7.;
    k.tail_up = 0.25;
    k.tail_curl = 0.;
    k.tail_side = 1.5 * way * much;
}
/// The wet dog.
fn shake_off(k: &mut Key, t: f32, s: f32) {
    let (fast, late) = ((t * 31.).sin(), (t * 31. - 1.1).sin());
    let stand = Key {
        hip_y: 23.,
        hip_z: -14.,
        chest_y: 22.5,
        chest_z: 9.,
        arch: 0.,
        neck_y: 18.,
        neck_z: 13.,
        nod: 0.12,
        turn: 0.,
        paw: paws((4.2, 15.), (4.2, -15.), (9.5, 10.5)),
        ..*k
    };
    *k = k.mix(stand, s);
    k.roll += 0.20 * late * s;
    k.lean += 0.42 * fast * s;
    k.twist += 0.08 * late * s;
    k.tail_side = 0.9 * late * s;
    k.ear_out += (0.7 + 0.8 * fast) * s;
    k.ear_l += 0.5 * fast * s;
    k.ear_r -= 0.5 * fast * s;
    k.lid = k.lid.max(s);
    k.jaw *= 1. - 0.7 * s;
}
/// One click. The head darts out and snaps at the toy, from the left or from
/// the right. Holding on turns it into a tug of war.
fn chomp(k: &mut Key, b: &Breed, a: &Act, t: f32) {
    let sign = if a.left { -1. } else { 1. };
    let back = track(t, &[(0., 0.), (0.08, 1.), (0.15, 0.), (TAP, 0.)]);
    let bite = track(t, &[(0.08, 0.), (0.15, 1.), (0.25, 1.), (TAP, 0.)]);
    let gape = track(t, &[(0., 0.), (0.08, 1.3), (0.13, 1.3), (0.16, 0.25)]);
    let tug = a.tug;
    let pull = (a.t * 13.).sin() * tug;
    reach_down(k, b, a, bite, tug);
    k.lean += sign * (0.34 * bite - 0.2 * back) * (1. - 0.6 * tug) + 0.12 * pull;
    k.turn += 0.30 * pull;
    k.twist += 0.05 * pull;
    k.neck_y += 5. * back;
    k.neck_z -= 5. * back;
    k.nod -= 0.22 * back;
    k.jaw = k.jaw * (1. - bite.max(back)) + gape * (1. - 0.3 * bite);
    k.tongue *= 1. - bite.max(back);
    k.ear_back += 0.25 * bite;
    k.ear_out += 0.5 * back + 0.25 * pull.abs();
    k.lid *= 1. - bite.max(back);
    if tug > 0. {
        // Feet planted, weight on the back legs.
        k.hip_y -= 5. * tug;
        k.hip_z -= 2. * tug + 1.5 * pull.abs();
        both(k, [FL, FR], |s, _| V(s * 8.5, 4.2, 20.), tug);
        k.tail_side = 0.9 * a.wag.0.sin();
    }
}
/// Puts the mouth on the toy, wherever that is within reach.
fn reach_down(k: &mut Key, b: &Breed, a: &Act, s: f32, tug: f32) {
    let far = a.ball.0.hypot(a.ball.1).clamp(24., 52.) - 1.5 * tug;
    // From the middle of the head to the front teeth.
    let head = far - 18.8 - b.snout;
    let shy = (head - 16.).min(0.) * 0.7;
    let d = Key {
        chest_y: 17.,
        chest_z: 9. + shy,
        hip_z: k.hip_z + shy * 0.5,
        neck_y: 1.5,
        neck_z: head - 9. - shy,
        nod: 0.34,
        ..*k
    };
    *k = k.mix(d, s);
}
/// The middle button. Up on the hind legs and down into a play bow.
fn slam(k: &mut Key, a: &Act, t: f32) {
    let up = track(t, &[(0., 0.), (0.11, 1.), (0.18, 0.), (TAP, 0.)]);
    let down = track(t, &[(0.11, 0.), (0.18, 1.), (0.28, 1.), (TAP, 0.)]);
    for (i, sign) in [(FL, -1.), (FR, 1.)] {
        let goal = reach(a, sign, 33.);
        k.paw[i] = k.paw[i].mix(V(sign * 13., 48., 22.), up).mix(goal, down);
    }
    k.chest_y += 15. * up - 9. * down;
    k.chest_z += -8. * up + 5. * down;
    k.hip_y += -4. * up + 4. * down;
    k.neck_y -= 5. * down;
    k.nod += 0.05 * down - 0.2 * up;
    k.jaw = k.jaw.max(1.1 * up.max(down));
    k.ear_out += 0.8 * up;
    k.tail_up += 0.5 * down;
    k.lid *= 1. - up.max(down);
}
/// On the back with all four feet in the air.
fn belly_up(k: &mut Key, s: f32, t: f32) {
    let w = (t * 7.).sin();
    let over = smooth(s);
    let flat = Key {
        hip_y: 16.,
        hip_z: -10.,
        chest_y: 15.,
        chest_z: 7.,
        arch: 1.,
        neck_y: 2.,
        neck_z: 20.,
        nod: 0.95,
        turn: 0.,
        lean: 0.16 * w,
        tail_up: 0.05,
        tail_curl: 0.,
        twist: k.twist + 0.05 * w,
        lid: 0.,
        jaw: 0.8,
        tongue: 1.,
        ..*k
    };
    *k = k.mix(flat, over);
    k.roll += over * PI * 0.94;
    for i in 0..4 {
        let w = (t * 8. + i as f32 * 1.9).sin();
        let (front, sign) = (i < 2, if i % 2 == 0 { -1. } else { 1. });
        let z = if front { 13. } else { -13. };
        let up = V(
            sign * if front { 6.5 } else { 11. },
            if front { -4. } else { -10. } + 2.2 * w,
            z + 2.2 * w,
        );
        k.paw[i] = k.paw[i].mix(up, over);
    }
}
/// Rolls over sideways, like a trick for a biscuit.
fn roll_over(k: &mut Key, a: &Act) {
    let flat = Key {
        hip_y: 16.5,
        hip_z: -11.,
        chest_y: 16.5,
        chest_z: 7.,
        arch: 0.,
        neck_y: 3.,
        neck_z: 16.,
        nod: 0.3,
        turn: 0.,
        lean: 0.,
        tail_up: 0.,
        tail_curl: 0.,
        jaw: 0.7,
        tongue: 0.8,
        paw: paws((6., 15.), (6., -9.), (7., 9.)),
        ..*k
    };
    *k = k.mix(flat, a.curl);
    k.roll += rolled(a);
}
/// Too much shaking. It spins, sits down hard and sees stars.
fn plop(k: &mut Key, a: &Act) {
    let t = 1. - a.tumble;
    let turns = track(t, &[(0., 0.), (0.34, 1.)]);
    let down = track(t, &[(0.27, 0.), (0.36, 1.), (0.84, 1.), (0.95, 0.)]);
    let hop = track(t, &[(0.34, 0.), (0.37, 1.), (0.41, 0.)]);
    let sway = (a.t * 5.).sin() * down;
    let sat = Key {
        hip_y: 14.5,
        hip_z: -5.,
        chest_y: 33.,
        chest_z: -1.,
        arch: -1.,
        neck_y: 20.,
        neck_z: 6.,
        nod: 0.02 + 0.1 * (a.t * 5.).cos(),
        lean: 0.26 * sway,
        turn: 0.12 * sway,
        tail_up: -0.2,
        tail_curl: 0.,
        tail_side: 0.3,
        lid: 0.,
        jaw: 0.75,
        tongue: 1.,
        // Hind legs out in front, like a teddy bear.
        paw: [
            V(-7., 4.2 + 5., 13.),
            V(7., 4.2 + 5., 13.),
            V(-17., 5., 17.),
            V(17., 5., 17.),
        ],
        ..*k
    };
    let spin = turns * (1. - down);
    k.lean += 0.22 * (turns * PI).sin();
    k.ear_out += 0.9 * (turns * PI).sin();
    k.jaw = k.jaw.max(0.7 * spin);
    k.lid = 0.;
    *k = k.mix(sat, down);
    k.twist += TAU * 2. * turns + 0.08 * sway;
    k.lift += 3. * hop;
}
/// Two barks, one long howl, or ears down when it has to be quiet.
fn speak(k: &mut Key, b: &Breed, a: &Act) {
    let t = 1.3 - a.meow;
    let on = track(t, &[(0., 0.), (0.12, 1.), (1.05, 1.), (1.3, 0.)]);
    k.lid *= 1. - on;
    k.tongue *= 1. - on;
    k.jaw *= 1. - on;
    if a.say == Say::Hush {
        k.nod += 0.16 * on;
        k.neck_y -= 3. * on;
        k.ear_back += 0.55 * on;
        return;
    }
    if a.say == Say::Note || a.say == Say::Meow && b.howls {
        k.nod -= 0.62 * on;
        k.neck_y += 3. * on;
        k.neck_z -= 3. * on;
        k.ear_back += 0.35 * on;
        k.lid = k.lid.max(0.9 * on);
        k.jaw = on * (0.85 + 0.12 * (a.t * 21.).sin());
        return;
    }
    let small = if a.say == Say::Small { 0.5 } else { 1. };
    let hit = |at: f32| track(t, &[(at, 0.), (at + 0.07, 1.), (at + 0.24, 0.)]);
    let bark = (hit(0.14) + hit(0.50)) * small;
    k.nod -= 0.12 * on + 0.16 * bark;
    k.neck_y += 1.5 * on;
    k.neck_z += 1. * on + 3. * bark;
    k.chest_y += 3. * bark;
    k.lift += 2.6 * bark;
    k.jaw = 0.12 * on + 1.3 * bark;
    k.ear_out += 0.35 * bark;
}
fn trick(k: &mut Key, b: &Breed, a: &Act) {
    match a.antic {
        Antic::Push => {
            // Nudges the toy along with its nose.
            for (i, start) in NUDGES.into_iter().enumerate() {
                let s = track(
                    a.at - start,
                    &[(-0.26, 0.), (0.08, 1.), (0.24, 1.), (0.55, 0.)],
                );
                reach_down(k, b, a, s, 0.);
                k.lean += if i == 0 { -0.16 } else { 0.16 } * s;
                k.jaw *= 1. - s;
                k.tongue *= 1. - s;
                k.tail_up += 0.3 * s;
            }
        }
        Antic::Pounce => {
            // Elbows on the floor and the rest up in the air. Then it jumps.
            let bow = track(a.at, &[(0., 0.), (0.2, 1.), (0.76, 1.), (0.86, 0.)]);
            let land = track(a.at, &[(0.96, 0.), (1.05, 1.), (1.45, 1.), (1.85, 0.)]);
            let fly = ((a.at - 0.8) / 0.24).clamp(0., 1.);
            let air = (fly * PI).sin();
            k.lift += 15. * air + 1.5 * (a.at * 21.).sin().max(0.) * bow;
            let low = Key {
                chest_y: 13.,
                chest_z: 9.,
                hip_y: 29.,
                neck_y: 15.,
                neck_z: 11.,
                nod: -0.16,
                tail_up: k.tail_up + 0.35,
                jaw: 0.75,
                tongue: 0.9,
                ..*k
            };
            *k = k.mix(low, bow.max(land * 0.7));
            both(k, [FL, FR], |s, _| V(s * 9.5, 4.2, 28.), bow);
            both(k, [FL, FR], |s, _| V(s * 8., 20., 32.), air);
            both(k, [BL, BR], |_, p| V(p.0, 10., -30.), air);
            for (i, sign) in [(FL, -1.), (FR, 1.)] {
                k.paw[i] = k.paw[i].mix(reach(a, sign, 31.), land);
            }
            k.ear_out += 0.9 * air;
        }
        Antic::Stretch => {
            let s = track(a.at, &[(0., 0.), (0.45, 1.), (1.2, 1.), (1.65, 0.)]);
            let bow = Key {
                chest_y: 12.5,
                chest_z: 8.,
                hip_y: 29.,
                hip_z: -15.,
                arch: -2.,
                neck_y: 18.,
                neck_z: 10.,
                nod: -0.3,
                turn: 0.,
                ear_back: 0.3,
                lid: 1.,
                jaw: 1.2 * smooth((a.at - 0.4) * 3.),
                tongue: 0.5,
                paw: paws((4.2, 33.), (4.2, -17.), (7.5, 8.)),
                ..*k
            };
            *k = k.mix(bow, s);
        }
        _ => {}
    }
}

/// Everything on the neck. `covered` hides the ears under a hood.
pub fn head(sc: &mut Scene, h: Frame3, b: &Breed, k: &Key, a: &Act, covered: bool) {
    let lab = b.coat == Coat::Lab;
    if lab {
        // Longer than it is wide, with a flat crown and lean cheeks.
        sc.blob(h, V(0., 1.4, -2.), V(17., 14.6, 17.6), Mat::Head, HEAD);
        sc.blob(h, V(0., -4., 0.5), V(15.4, 11.4, 15.), Mat::Head, HEAD);
    } else {
        sc.blob(h, V(0., 0.4, -0.5), V(19.6, 17., 17.), Mat::Head, HEAD);
        sc.blob(h, V(0., -5., 1.5), V(17.6, 11., 15.), Mat::Head, HEAD);
    }
    if b.cheeks && !covered {
        for sign in [-1., 1.] {
            let (from, to) = (V(sign * 12.5, -5., 0.), V(sign * 18.4, -11.6, -2.));
            sc.rod(h, from, to, 6.8, 2.8, Mat::Head, HEAD);
            if b.coat == Coat::White {
                // Shaggy all the way down the neck.
                for (x, y, z) in [(20.6, -5.2, -4.), (13.4, -16.2, -1.)] {
                    let to = V(sign * x, y, z);
                    sc.rod(h, V(sign * 11.5, -5., -1.), to, 6.4, 2., Mat::Head, HEAD);
                }
            }
        }
    }
    let far = b.snout;
    let gape = k.jaw.max(0.);
    if gape > 0.06 {
        // The lower jaw drops and shows what is inside.
        let j = h.sub(V(0., -8.6, 5.), Rot::x(0.30 * gape));
        let r = V(5.6, 2.6, 9.6 + far * 0.7);
        let e = sc.blob(j, V(0., -1.7, 6.4), r, Mat::Snout, SNOUT);
        // Painted like the chin, not like the bridge.
        e.rest = e.rest - V(0., JAW, 0.);
        let r = V(5., 2.2 + 0.7 * gape, 9. + far * 0.7);
        sc.blob(j, V(0., 0.1, 6.4), r, Mat::Solid(MOUTH), SNOUT);
        let out = k.tongue.clamp(0., 1.) * smooth(gape * 3.);
        if out > 0.05 {
            // It hangs over the edge and bobs with every breath.
            let bob = 0.5 * (a.t * 19.).sin();
            let lip = 13.6 + far * 0.85;
            for i in 0..=18 {
                let t = i as f32 / 18.;
                let over = ((t - 0.45) / 0.55).max(0.);
                let y = 1.5 - 6.4 * out * over.powf(1.3) + bob * t;
                let z = 6. + (lip - 6.) * (t / 0.55).min(1.) + 0.9 * (over * PI).sin();
                let r = V(2.9 - 0.7 * over.powi(3), 1.2, 1.5);
                sc.blob(j, V(0., y, z), r, Mat::Solid(TONGUE), SNOUT);
            }
        }
    }
    let tip = if lab {
        // Long, deep and square. The bridge runs almost level from the brow.
        for i in 0..=10 {
            let t = i as f32 / 10.;
            let at = V(0., -5.6 + 0.2 * t, 9. + 13.8 * t);
            let r = V(9.6 - 1.7 * t, 8.4 - 1.2 * t, 5.4 - 0.6 * t);
            sc.blob(h, at, r, Mat::Snout, SNOUT);
        }
        // The forehead slopes down to it between the eyes.
        for i in 0..=12 {
            let t = i as f32 / 12.;
            let at = V(0., 5.4 - 7. * t.powf(0.6), 9.2 + 12.2 * t);
            let r = V(5.4, 6. - 2. * t, 6. - 2. * t);
            sc.blob(h, at, r, Mat::Snout, HEAD);
        }
        for sign in [-1., 1.] {
            let at = V(sign * 3.4, -8.6, 19.8);
            sc.blob(h, at, V(4.6, 4.2, 7.2), Mat::Snout, SNOUT);
        }
        V(0., -1.6, 27.)
    } else {
        let r = V(8., 5.3, 8.8 + far);
        sc.blob(h, V(0., -6.2, 10.5), r, Mat::Snout, SNOUT);
        // Two soft lips under the nose.
        for sign in [-1., 1.] {
            let at = V(sign * 2.9, -8., 14.2 + far);
            sc.blob(h, at, V(4.6, 3.6, 4.6), Mat::Snout, SNOUT);
        }
        V(0., -3.9, 18.6 + far)
    };
    let nose = Mat::Solid(b.fur.nose);
    let wide = match b.coat {
        Coat::White => 1.2,
        Coat::Lab => 1.25,
        _ => 1.,
    };
    sc.blob(h, tip, V(3.3 * wide, 2.5 * wide, 2.4), nose, SNOUT);
    if b.coat == Coat::White {
        // Darker around the nostrils.
        for sign in [-1., 1.] {
            let at = tip + V(sign * 1.9, -1., 1.1);
            sc.blob(h, at, V(1.2, 1., 1.2), Mat::Solid(0x7d4c48), SNOUT);
        }
    }
    let shine = if b.coat == Coat::White {
        0xdba79c
    } else {
        0x8f8a92
    };
    let at = tip + V(-0.9, 1.3, 1.4);
    sc.blob(h, at, V(1.1, 0.7, 0.8), Mat::Solid(shine), SNOUT);
    if covered {
        return;
    }
    if b.coat == Coat::Curls {
        // The topknot.
        sc.blob(h, V(0., 13.5, -1.), V(12.8, 8.6, 11.6), Mat::Head, HEAD);
        sc.blob(h, V(0., 18.5, -2.), V(8.6, 6.4, 8.), Mat::Head, HEAD);
    }
    for sign in [-1., 1.] {
        match b.ears {
            Ears::Prick => prick(sc, h, sign, b, k),
            Ears::Drop => drop(sc, h, sign, b, k),
        }
    }
}
fn prick(sc: &mut Scene, h: Frame3, sign: f32, b: &Breed, k: &Key) {
    let wide = match b.coat {
        Coat::Corgi | Coat::White => 7.2,
        _ => 6.3,
    };
    let turn = Rot::z(-sign * (0.17 + k.ear_out * 0.35));
    let back = -k.ear_back - if sign < 0. { k.ear_l } else { k.ear_r };
    let f = h.sub(
        V(sign * 10.4, 9.5, -2.),
        Rot::x(back)
            .then(turn)
            .then(Rot::y(sign * 0.36 * (1. - k.perk))),
    );
    for i in 0..=24 {
        let t = i as f32 / 24.;
        let w = 2. + wide * (1. - t).powf(0.72);
        let depth = 1.7 + 3.8 * (1. - t);
        let at = V(0., b.ear * t, 1.2 * t - depth * 0.4);
        let e = sc.blob(
            f,
            at,
            V(w, w.min(2.8), depth),
            Mat::Ear { left: sign < 0. },
            HEAD,
        );
        e.rest = V(0., t, 0.);
        e.scale = V(1. / w, 1. / b.ear, 1. / depth);
    }
}
fn drop(sc: &mut Scene, h: Frame3, sign: f32, b: &Breed, k: &Key) {
    let one = if sign < 0. { k.ear_l } else { k.ear_r };
    let out = (0.06 + k.ear_out + one).clamp(-0.1, 2.2);
    let back = k.ear_back * 0.5 - 0.18 * k.perk;
    let lab = b.coat == Coat::Lab;
    let from = if lab {
        V(sign * 12., 11.6, -3.5)
    } else {
        V(sign * 14.2, 10.6, -1.5)
    };
    let f = h.sub(from, Rot::x(back).then(Rot::z(sign * out)));
    let full = if b.coat == Coat::Curls { 1.5 } else { 1. };
    for i in 0..=22 {
        let t = i as f32 / 22.;
        // Over the edge of the skull first and then straight down.
        let x = 1. + 5.8 * (t * 2.6).min(1.57).sin();
        let y = 1.2 * (t * 9.).min(PI).sin() - b.ear * t * (0.55 + 0.45 * t);
        // A lab's ears are triangles that point at the corner of the mouth.
        let (w, z) = if lab {
            (2. + 7. * (1. - t).powf(0.75) * smooth(t * 8. + 0.3), 8. * t)
        } else {
            (3. + 4.4 * (PI * (0.10 + 0.72 * t)).sin(), 1.5 * t)
        };
        let e = sc.blob(
            f,
            V(sign * x, y, z),
            V(2.3 * full, w.min(3.2), w * (0.85 + 0.15 * full)),
            Mat::Ear { left: sign < 0. },
            HEAD,
        );
        e.rest = V(0., t, 0.);
        e.scale = V(1., 1. / b.ear, 1.);
    }
}

pub fn tail(sc: &mut Scene, base: Frame3, hips: Frame3, b: &Breed, a: &Act, k: &Key) {
    if b.tail == Tail::Nub {
        let at = V(2.6 * k.tail_side, 5., -15.4);
        sc.ball(hips, at, 5., Mat::Tail, TAIL);
        return;
    }
    let low = 9. * a.lie.max(a.sit * 0.7);
    let mut at = base.local(hips.at(V(0., 5., -10.))) - V(0., low, 0.);
    let length = match b.tail {
        Tail::Plume => 46.,
        Tail::Curl => 40.,
        Tail::Otter => 43.,
        Tail::Feather => 45.,
        Tail::Whip => 38.,
        _ => 26.,
    };
    let n = 28;
    let step = length / n as f32;
    // On its back, the tail hangs out on the other side.
    let floor = 1. - smooth(k.roll.abs() * 1.4);
    for i in 0..=n {
        let s = i as f32 / n as f32;
        let hump = (PI * (0.08 + 0.80 * s)).sin();
        let r = match b.tail {
            Tail::Plume => 3.8 + 4. * hump,
            Tail::Curl => 4.2 + 2.2 * hump,
            Tail::Otter => 4.4 - 2.4 * s,
            Tail::Feather => 3.2 + 2.4 * hump,
            Tail::Whip => 3.6 - 1.7 * s,
            _ => 2.6 + 4.6 * smooth((s - 0.62) / 0.16),
        };
        let lift = k.tail_up + k.tail_curl * s * 1.6;
        let swing = k.tail_side * s.powf(0.62) + 0.06 * s * (a.t * 3.1 - s * 3.).sin();
        let dir = V(
            swing.sin() * lift.cos(),
            lift.sin(),
            -swing.cos() * lift.cos(),
        );
        let ground = r * 0.8 - base.at(at).1;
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
        let y = z.cross(x);
        let f = base.sub(at, Rot(x, y, z));
        // Long hair hangs from the lower side.
        let hang = match b.tail {
            Tail::Feather => 3.4 * hump,
            // In locks that end in small points.
            Tail::Plume => (3.4 + 1.9 * (s * 4.2).fract()) * hump,
            _ => 0.,
        };
        let big = V(r, r + hang * 0.6, r);
        let e = sc.blob(f, V(0., -hang * 0.6, 0.), big, Mat::Tail, TAIL);
        e.rest = V(0., 0., s);
        e.scale = V(1., 1., -1. / length);
        at = at + dir * step;
    }
}

/// Flattens the fur like a map, so that small marks keep their size.
fn chart(mat: Mat, V(x, y, z): V) -> (f32, f32) {
    match mat {
        // The crown has its own sheet, or all marks would meet at the top.
        Mat::Head if y > 11. => (x, z + 40.),
        Mat::Head => (x.atan2(z) * 16., y),
        Mat::Snout => (x.atan2(y + 7.) * 5., z),
        Mat::Leg { .. } if y < -0.02 => (x + z * 0.6, z * 0.7 - y + 9.),
        Mat::Leg { .. } => (x.atan2(z) * 6., y * 24.),
        Mat::Tail => (x.atan2(y) * 3., z * 36.),
        Mat::Ear { .. } => (z, y * 20.),
        _ => (x.atan2(y) * 14., z),
    }
}
/// Scattered dots. `size` is how far apart they are, `share` how many of the
/// places have one, and `most` the largest radius.
fn dots((u, v): (f32, f32), size: f32, share: f32, most: f32) -> bool {
    let (u, v) = (u / size, v / size);
    let row = v.floor();
    let u = u + 0.5 * row;
    let cell = u.floor();
    let any = |salt: f32| {
        let v = (cell * 12.99 + row * 78.23 + salt * 4.14).sin();
        (v * 437.58).rem_euclid(1.)
    };
    if any(4.) > share {
        return false;
    }
    let r = most * (0.62 + 0.38 * any(5.));
    let at = |salt: f32| r + (1. - 2. * r) * any(salt);
    hyp(u - cell - at(1.), v - row - at(2.)) < r
}
fn spotted(mat: Mat, p: V) -> bool {
    let size = match mat {
        Mat::Head => 7.5,
        Mat::Snout => 4.6,
        Mat::Leg { .. } => 6.5,
        Mat::Tail => 7.,
        _ => 9.,
    };
    dots(chart(mat, p), size, 0.8, 0.34)
}
/// Small freckles.
fn ticked(mat: Mat, p: V) -> bool {
    dots(chart(mat, p), 2.3, 0.62, 0.3)
}
/// Tight little curls in three tones.
fn curly(f: &Fur, mat: Mat, p: V) -> u32 {
    let (u, v) = chart(mat, p);
    let row = (v / 4.6).floor();
    let along = u + if row as i32 % 2 == 0 { 0. } else { 2.7 };
    let u = along - (along / 5.4).round() * 5.4;
    let v = v - (row + 0.4) * 4.6;
    let r = hyp(u, v);
    match r {
        r if (r - 2.2).abs() < 0.38 && v > -0.6 => f.dark,
        r if r < 1.5 && v > 0.3 => f.light,
        _ => f.base,
    }
}

pub fn paint(look: &Look, b: &Breed, mat: Mat, p: V) -> u32 {
    let f = &b.fur;
    let V(x, y, z) = p;
    let side = x.abs();
    match mat {
        Mat::Head => {
            if z > 1. {
                let lab = b.coat == Coat::Lab;
                let eyes = Eyes {
                    at: if lab { (8.2, 3.) } else { (8.5, 2.) },
                    size: if lab { (3., 3.3) } else { (3.5, 4.) },
                    iris: f.iris,
                    pupil: f.pupil,
                    ring: f.ring,
                    ink: f.ink,
                };
                // Huskies have slanted eyes.
                let slant = if b.coat == Coat::White { 0.2 } else { 0. };
                let y = y - slant * (side - eyes.at.0);
                if let Some(c) = look.eyes(&eyes, side, x, y) {
                    return c;
                }
            }
            skull(b, p)
        }
        Mat::Snout => {
            let front = if b.coat == Coat::Lab {
                23.4
            } else {
                14. + b.snout
            };
            // A line down from the nose that parts into a smile.
            if z > front && y < -5.6 {
                let curl = (y + 10.1 + (side * 0.62).wave() * 1.2).abs() < 0.5 && side < 5.4;
                if side < 0.42 && y > -10. || curl {
                    return f.lip;
                }
            }
            match b.coat {
                Coat::Lab => {
                    let tick = ticked(mat, p);
                    // A white patch behind the nose that runs out to a point.
                    let wide = 1. + 0.72 * (z - 20.) + 0.7 * (z * 1.7).wave();
                    let patch = z > 20. && y > -3.8 - 0.4 * (z - 21.).max(0.) && side < wide;
                    let chin =
                        y < -JAW / 2. && z > 14.5 || y < -10.4 - 0.5 * (23. - z).max(0.) && z > 17.;
                    if patch || chin {
                        let rim = chin || side > wide - 2.2;
                        if tick && rim {
                            f.dark
                        } else {
                            f.white
                        }
                    } else {
                        f.base
                    }
                }
                Coat::Golden => f.light,
                Coat::Curls => curly(f, mat, p),
                Coat::Spots if z > 6. && y > -8. && spotted(mat, p) => f.dark,
                Coat::Shiba | Coat::Beagle | Coat::Corgi if side < 7. && y > -3. && z < 11. => {
                    skull(b, p)
                }
                _ => f.white,
            }
        }
        Mat::Body => {
            let wave = (z * 0.45).wave() * 0.9 + (side * 0.6).cowave() * 0.7;
            let bib = z > 9.5 + (y + 5.) * 0.55 + wave && side < 11.5 && y < 10.;
            let belly = y < -7.4 + wave && side < 10.;
            match b.coat {
                Coat::Lab => {
                    // A white shield on the chest.
                    let wide = 9.2 - 0.05 * (y + 3.).powi(2) + 0.5 * (y * 0.9).wave();
                    if z > 11. && side < wide {
                        f.white
                    } else {
                        f.base
                    }
                }
                Coat::Golden => {
                    if bib || belly {
                        f.light
                    } else if y > 11.5 + wave && side < 7. {
                        f.dark
                    } else {
                        f.base
                    }
                }
                Coat::Shiba | Coat::Corgi if bib || belly => f.white,
                Coat::Corgi if z > 10. + wave && y < 12. => f.white,
                Coat::Beagle => {
                    if bib || belly || y < -4. + wave {
                        f.white
                    } else if y > 2.5 + wave * 1.5 && z < 10. {
                        f.dark
                    } else {
                        f.base
                    }
                }
                Coat::Spots if spotted(mat, p) => f.dark,
                Coat::Curls => curly(f, mat, p),
                _ => f.base,
            }
        }
        Mat::Leg { front } => {
            let edge = y + 0.03 * (x * 1.3).wave();
            let sock = match b.coat {
                Coat::White => return f.base,
                Coat::Lab => {
                    return if y < -0.02 && z > -3. || (0. ..0.09).contains(&y) {
                        if ticked(mat, p) {
                            f.dark
                        } else {
                            f.white
                        }
                    } else {
                        f.base
                    };
                }
                Coat::Shiba => 0.34,
                Coat::Corgi if front => 0.72,
                Coat::Corgi => 0.42,
                Coat::Beagle => 0.66,
                Coat::Spots => return if spotted(mat, p) { f.dark } else { f.base },
                Coat::Curls => return curly(f, mat, p),
                Coat::Golden => return if y < 0.06 { f.light } else { f.base },
            };
            if edge < sock {
                f.white
            } else {
                f.base
            }
        }
        Mat::Tail => match b.coat {
            Coat::Lab if z > 0.86 => f.white,
            Coat::Golden if y < -1. => f.light,
            // The pale underside faces out where the tail is rolled up.
            Coat::Shiba if y < 0.6 && z > 0.15 => f.white,
            Coat::Beagle if z > 0.7 => f.white,
            Coat::Beagle if z < 0.62 => f.dark,
            Coat::Spots if spotted(mat, p) => f.dark,
            Coat::Curls => curly(f, mat, p),
            _ => f.base,
        },
        Mat::Ear { .. } => match (b.ears, b.coat) {
            (Ears::Prick, _) => {
                if z > 0.05 && side < 0.58 && y < 0.82 && y > 0.02 {
                    f.ear
                } else if y > 0.82 {
                    f.dark
                } else {
                    f.base
                }
            }
            (_, Coat::Curls) => curly(f, mat, p),
            (_, Coat::Golden) if y > 0.75 => f.dark,
            _ => f.ear,
        },
        _ => f.base,
    }
}
fn skull(b: &Breed, p: V) -> u32 {
    let V(x, y, z) = p;
    let f = &b.fur;
    let side = x.abs();
    match b.coat {
        Coat::White => {
            // All one white, so only a fine line shows where the muzzle starts.
            let far = V(x / 8., (y + 6.2) / 5.3, (z - 10.5) / (8.8 + b.snout)).len();
            if z > 4. && y < -3.4 && (1. ..1.09).contains(&far) {
                CREASE
            } else {
                f.base
            }
        }
        Coat::Lab => f.base,
        Coat::Golden => {
            let low = y < -6. + (side * 0.8).wave() * 0.7;
            let brow = z > 2. && hyp((side - 7.5) / 3.6, (y - 8.6) / 1.7) < 1.;
            if low || brow {
                f.light
            } else {
                f.base
            }
        }
        Coat::Shiba => {
            let cheek = z > -4. && y < -2.6 + (side - 9.).max(0.) * 0.42;
            let brow = z > 2. && hyp((side - 6.) / 2.3, (y - 8.4) / 1.8) < 1.;
            if cheek || brow {
                f.white
            } else {
                f.base
            }
        }
        Coat::Corgi => {
            let blaze = z > 0. && side < 1.7 + (4. - y).max(0.) * 0.42;
            if blaze || y < -6.5 + (side * 0.8).wave() * 0.6 {
                f.white
            } else {
                f.base
            }
        }
        Coat::Beagle => {
            let blaze = z > 0. && side < 1.5 + (2. - y).max(0.) * 0.5;
            if blaze || y < -7.5 && z > 0. {
                f.white
            } else if y > 13. && z < 0. {
                f.dark
            } else {
                f.base
            }
        }
        Coat::Spots => {
            if spotted(Mat::Head, p) {
                f.dark
            } else {
                f.base
            }
        }
        Coat::Curls => curly(f, Mat::Head, p),
    }
}
