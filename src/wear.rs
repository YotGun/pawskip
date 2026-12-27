//! Hats and the bowtie collar, built as real parts so they hold from any angle.
use crate::{
    coat::{Mat, BUNNY},
    figure::Act,
    model::Settings,
    rig::*,
};
use std::f32::consts::{PI, TAU};

const HAT: u8 = 10;
const TOP: u8 = 11;
const BOW: u8 = 12;
const BELL: u8 = 13;
const GOLD: u32 = 0xf2bd3f;
const GOLD_DARK: u32 = 0x9c6a1d;
const CREAM: u32 = 0xfffaee;

/// The PetSoKoo bunny ear bowtie collar. Red karakusa cotton, two pointed ears
/// pinched under a gold loop, a round bell beside an oval koban charm and a
/// black cat face breakaway buckle.
pub fn collar(sc: &mut Scene, s: Settings, root: Frame3, chest: V, head: Frame3, a: &Act) {
    if !s.collar {
        return;
    }
    let bunny = s.pet == BUNNY;
    let up = (head.o - chest).unit();
    let c = chest.mix(head.o, 0.47);
    // Follow half of the head's turn, like a loose collar would.
    let fwd = (root.m.2 + head.m.2 * 0.7).unit();
    let x = up.cross(fwd).unit();
    let ring = Frame3 {
        o: c,
        m: Rot(x, up, x.cross(up)),
    };
    let r = if bunny { 11.2 } else { 12.4 };
    for i in 0..36 {
        let t = i as f32 / 36. * TAU;
        let b = sc.blob(
            ring.sub(V(t.sin() * r, 0., t.cos() * r), Rot::y(t)),
            V(0., 0., 0.),
            V(1.9, 2.5, 1.3),
            Mat::Cloth,
            BOW,
        );
        b.rest = V(t * r, 1.3, 0.);
    }
    let buckle = ring.sub(V(1.95f32.sin() * r, 0., 1.95f32.cos() * r), Rot::y(1.95));
    let black = Mat::Solid(0x2c2a2e);
    sc.blob(buckle, V(0., 0., 1.), V(3.6, 3.1, 1.6), black, BELL);
    for e in [-1., 1.] {
        sc.rod(
            buckle,
            V(e * 2.1, 1.8, 1.),
            V(e * 2.8, 4., 1.),
            1.3,
            0.5,
            black,
            BELL,
        );
    }

    // The knot sits just under the chin, on top of the ruff.
    let sway = (a.phase * 2.).sin() * 0.10 * a.run.max(a.walk * 0.5) + (a.t * 2.3).sin() * 0.02;
    let front = Frame3 {
        o: ring.at(V(0., -1.2, r + 1.2)),
        m: Rot(x, V(0., 1., 0.), x.cross(V(0., 1., 0.))),
    }
    .sub(V(0., 0., 0.), Rot::z(sway).then(Rot::x(-0.42)));
    let flap = 0.10 * (a.phase * 2.).cos() * a.run;
    for e in [-1., 1.] {
        // Each half is a long leaf, narrow at the knot, full in the middle
        // and drawn to a point.
        let f = front.sub(V(e * 0.8, 0., 0.), Rot::z(e * (0.86 + flap)));
        let len = 16.5;
        for i in 0..=24 {
            let t = i as f32 / 24.;
            let w = 0.9 + 4.3 * (PI * t.powf(0.80)).sin().max(0.).powf(0.85) + 0.7 * (1. - t);
            let bow = 1.5 * (PI * t).sin();
            let b = sc.blob(
                f,
                V(e * -0.9 * (PI * t).sin(), -len * t, bow),
                V(w, 1.4, 1.3),
                Mat::Cloth,
                BOW,
            );
            b.rest = V(b.rest.0 + e * 30., b.rest.1 + 1.5, 0.);
        }
    }
    sc.blob(front, V(0., -0.4, 1.2), V(2.2, 2., 1.7), Mat::Cloth, BOW)
        .rest = V(3., 2., 0.);
    // Gold triangle loop.
    let gold = Mat::Solid(GOLD);
    let swing = front.sub(V(0., -0.4, 3.2), Rot::z(-sway * 1.6));
    for (p, q) in [
        (V(0., 0.4, 0.), V(-1.5, -3., 0.5)),
        (V(0., 0.4, 0.), V(1.5, -3., 0.5)),
        (V(-1.5, -3., 0.5), V(1.5, -3., 0.5)),
    ] {
        sc.rod(swing, p, q, 0.5, 0.5, gold, BOW);
    }
    let bell = swing.sub(V(-2.1, -5.9, 0.8), Rot::ID);
    sc.ball(bell, V(0., 0., 0.), 2.9, gold, BELL);
    sc.blob(
        bell,
        V(-0.9, 1., 2.2),
        V(0.9, 0.8, 0.7),
        Mat::Solid(0xfff3c4),
        BELL,
    );
    sc.blob(
        bell,
        V(0., -1.2, 2.2),
        V(1.8, 0.5, 0.8),
        Mat::Solid(GOLD_DARK),
        BELL,
    );
    let charm = swing.sub(V(2.3, -6.6, 0.9), Rot::z(0.2));
    sc.blob(charm, V(0., 0., 0.), V(2., 3.2, 0.8), Mat::Koban, BELL);
}

pub fn hat(sc: &mut Scene, kind: usize, h: Frame3, a: &Act) {
    let bob = (a.phase * 2.).cos() * a.run;
    match kind {
        1 => {
            // Teddy fleece hood with an open face and tall lined ears.
            fn open(p: V) -> bool {
                p.2 < 0. || (p.0 / 16.6).powi(2) + ((p.1 + 2.) / 13.4).powi(2) > 1.
            }
            sc.blob(h, V(0., 0.6, -0.8), V(21.6, 19.2, 18.4), Mat::Fleece, HAT)
                .keep = Some(open);
            for i in 0..34 {
                let t = i as f32 / 34. * TAU;
                let (x, y) = (16.7 * t.cos(), -2. + 13.5 * t.sin());
                let z = (1. - (x / 21.6).powi(2) - ((y - 0.6) / 19.2).powi(2))
                    .max(0.)
                    .sqrt()
                    * 18.4;
                let r = 2.5 + 0.35 * (i as f32 * 2.4).sin();
                sc.ball(h, V(x, y, z - 1.2), r, Mat::Fleece, HAT);
            }
            for sign in [-1., 1.] {
                let lean = Rot::x(-0.16 - 0.18 * bob).then(Rot::z(-sign * 0.17));
                let f = h.sub(V(sign * 8., 14.5, -1.), lean.then(Rot::y(sign * 0.15)));
                for i in 0..=28 {
                    let t = i as f32 / 28.;
                    let w = 2. + 5.9 * (PI * (0.15 + 0.77 * t)).sin().powf(0.75);
                    let b = sc.blob(
                        f,
                        V(0., 31. * t, -1.5 * t * t),
                        V(w, 3., 3.2 - t),
                        Mat::HoodEar,
                        HAT,
                    );
                    b.rest = V(0., t, 0.);
                    b.scale = V(1. / w, 1. / 31., 1.);
                }
            }
        }
        2 => {
            // Crochet strawberry bonnet with a wavy white brim.
            sc.blob(h, V(0., 11.5, -1.), V(13.6, 13.4, 14.), Mat::Straw, HAT);
            for i in 0..44 {
                let t = i as f32 / 44. * TAU;
                let wave = (t * 11.).sin();
                let (s, c) = t.sin_cos();
                let r = 17.6 + 0.8 * wave;
                sc.ball(
                    h,
                    V(s * r, 11. + 1.5 * wave - 1.2 * c, c * r * 0.93 - 1.),
                    2.6,
                    Mat::Solid(CREAM),
                    TOP,
                );
                if i % 2 == 0 {
                    sc.ball(
                        h,
                        V(s * 14.6, 12.4 + 0.5 * wave, c * 14.4 - 1.),
                        2.6,
                        Mat::Solid(0xe04448),
                        HAT,
                    );
                }
            }
            for i in 0..5 {
                let f = h.sub(
                    V(0., 25., -1.),
                    Rot::y(i as f32 / 5. * TAU + 0.3).then(Rot::x(0.34)),
                );
                sc.blob(f, V(0., 0.4, 4.8), V(3., 1.3, 5.4), Mat::Leaf, TOP);
            }
            for (x, y, z) in [(4.8, 23., 6.6), (-7.4, 19.4, 8.)] {
                sc.ball(h, V(x, y, z), 1.6, Mat::Solid(CREAM), BELL);
            }
            // Red yarn ties, short enough to leave the bell clear.
            for sign in [-1., 1.] {
                let red = Mat::Solid(0xd8363d);
                sc.rod(
                    h,
                    V(sign * 17.6, 6., 1.),
                    V(sign * 15.2, -9., 3.),
                    0.95,
                    0.95,
                    red,
                    TOP,
                );
            }
        }
        3 => {
            // Pale blue satin bow.
            let f = h.sub(V(0., 18.4, 5.), Rot::x(-0.22).then(Rot::z(0.05 * bob)));
            for e in [-1., 1.] {
                for i in 0..=20 {
                    let t = i as f32 / 20.;
                    let w = 1.6 + 6.2 * (PI * (0.02 + 0.66 * t)).sin().powf(1.3);
                    sc.blob(
                        f,
                        V(e * (1.5 + 14.5 * t), 2.2 * t, 0.6 * (PI * t).sin()),
                        V(2.6, w, 3.4),
                        Mat::BlueBow,
                        HAT,
                    );
                    let u = t;
                    sc.blob(
                        f,
                        V(e * (1. + 8.6 * u), -1. - 9. * u, 1.6),
                        V(1.3 + 1.7 * u, 1.2, 1.2),
                        Mat::Solid(0xa3c1e8),
                        TOP,
                    );
                }
            }
            sc.blob(
                f,
                V(0., 0.2, 1.4),
                V(3., 3.6, 2.7),
                Mat::Solid(0xcfe2f9),
                BELL,
            );
        }
        4 => {
            sc.blob(h, V(0., 6.8, -1.4), V(20.4, 13.4, 17.8), Mat::Frog, HAT)
                .keep = Some(|p| p.1 > 6.8 - (p.2 * 0.08).min(0.));
            for sign in [-1., 1.] {
                let f = h.sub(
                    V(sign * 10., 19.4, 3.),
                    Rot::y(sign * 0.12).then(Rot::x(-0.12)),
                );
                sc.ball(f, V(0., 0., 0.), 5.6, Mat::FrogEye, HAT);
            }
        }
        5 => {
            let f = h.sub(
                V(0., 15.5, 0.),
                Rot::z(0.09 * bob + 0.03 * (a.t * 2.).sin()),
            );
            sc.rod(
                f,
                V(0., 0., 0.),
                V(0., 9., 0.),
                1.2,
                1.1,
                Mat::Solid(0x74a84f),
                HAT,
            );
            for e in [-1., 1.] {
                let l = f.sub(V(0., 8.6, 0.), Rot::z(-e * 1.02).then(Rot::x(0.12)));
                for i in 0..=10 {
                    let t = i as f32 / 10.;
                    let w = 0.8 + 4.5 * (PI * t.powf(0.8)).sin().max(0.);
                    sc.blob(l, V(0., 16. * t, 0.), V(w, 1.6, 1.1), Mat::Leaf, TOP);
                }
            }
        }
        6 => {
            let f = h.sub(V(0., 15.6, 0.), Rot::x(-0.05));
            let gold = Mat::Solid(GOLD);
            for i in 0..48 {
                let t = i as f32 / 48. * TAU;
                sc.blob(
                    f,
                    V(t.sin() * 9.4, 1.4, t.cos() * 9.4),
                    V(1.6, 2.9, 1.6),
                    gold,
                    HAT,
                );
            }
            for i in 0..5 {
                let t = i as f32 / 5. * TAU;
                let (s, c) = t.sin_cos();
                sc.rod(
                    f,
                    V(s * 9.4, 3., c * 9.4),
                    V(s * 11., 10.6, c * 11.),
                    3.,
                    0.9,
                    gold,
                    HAT,
                );
                sc.ball(
                    f,
                    V(s * 11.2, 11.8, c * 11.2),
                    1.6,
                    Mat::Solid(0xfff0b8),
                    BELL,
                );
            }
            sc.blob(
                f,
                V(0., 2.4, 10.8),
                V(1.7, 2., 1.),
                Mat::Solid(0xdd5a62),
                BELL,
            );
        }
        7 => {
            let f = h.sub(V(0., 15., 0.), Rot::z(-0.14).then(Rot::x(-0.08)));
            for i in 0..=20 {
                let t = i as f32 / 20.;
                let r = 9.2 * (1. - t) + 0.8;
                sc.blob(f, V(0., 22. * t, 0.), V(r, 1.6, r), Mat::Party, HAT);
            }
            sc.ball(f, V(0., 23.5, 0.), 3.4, Mat::Solid(CREAM), BELL);
        }
        _ => {}
    }
}
