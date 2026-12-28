//! Hats and the bowtie collar, built as real parts so they hold from any angle.
use crate::{
    coat::Mat,
    figure::Act,
    model::{bunny, smooth, Settings, LATTE},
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
/// The ties of the strawberry bonnet. Its menu picture leaves them out.
pub const YARN: u32 = 0xd8363d;

/// All collars share the band. The first is the PetSoKoo bunny ear bowtie. Red karakusa cotton, two pointed ears
/// pinched under a gold loop, a round bell beside an oval koban charm and a
/// black cat face breakaway buckle.
pub fn collar(sc: &mut Scene, s: Settings, root: Frame3, chest: V, head: Frame3, a: &Act) {
    if s.collar == 0 {
        return;
    }
    let bunny = bunny(s.pet);
    let cloth = Mat::Cloth {
        blue: s.collar == 2,
    };
    let band = match s.collar {
        3 => Mat::Solid(0x3c8a86),
        4 => Mat::Dots,
        _ => cloth,
    };
    let up = (head.o - chest).unit();
    let c = chest.mix(head.o, 0.47);
    // Follow half of the head's turn, like a loose collar would.
    let fwd = (root.m.2 + head.m.2 * 0.7).unit();
    // The way to the right survives a neck that points straight ahead.
    let side = root.m.0 + head.m.0 * 0.7;
    let x = (side - up * side.dot(up)).unit();
    let ring = Frame3 {
        o: c,
        m: Rot(x, up, x.cross(up)),
    };
    // Whatever hangs from it stays level.
    let level = V(fwd.2, 0., -fwd.0).unit();
    let r = if bunny { 11.2 } else { 12.4 };
    if s.collar == LATTE {
        return latte(sc, ring, r, level, a);
    }
    if s.collar == 5 {
        // Two tones of pearl, so that they read as single beads.
        for i in 0..24 {
            let t = i as f32 / 24. * TAU;
            let tone = [0xfffaf1, 0xe9d9cb][i % 2];
            let big = 2.1 + 0.9 * (t * 0.5).cos().abs().powi(6);
            let at = V(
                t.sin() * (r + 0.6),
                -0.6 - 0.9 * t.cos(),
                t.cos() * (r + 1.2),
            );
            sc.ball(ring, at, big, Mat::Solid(tone), BOW);
        }
        return;
    }
    for i in 0..36 {
        let t = i as f32 / 36. * TAU;
        let b = sc.blob(
            ring.sub(V(t.sin() * r, 0., t.cos() * r), Rot::y(t)),
            V(0., 0., 0.),
            V(1.9, 2.5, 1.3),
            band,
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

    // Tucked away while it rolls.
    let open = 1. - smooth(a.curl * 1.4);
    if open < 0.2 {
        return;
    }
    // The knot sits just under the chin, on top of the ruff.
    let sway = a.sway.1 * 0.9
        + (a.phase * 2.).sin() * 0.10 * a.run.max(a.walk * 0.5)
        + (a.t * 2.3).sin() * 0.02;
    let mut front = Frame3 {
        o: ring.at(V(0., -1.2, r + 1.2)),
        m: Rot(level, V(0., 1., 0.), level.cross(V(0., 1., 0.))),
    }
    .sub(
        V(0., 0., 0.),
        Rot::z(sway).then(Rot::x(-0.42 + a.sway.0 * 0.7 - a.sway.2 * 0.05)),
    );
    // Close to the floor, as in a nap, it spreads out there instead of
    // hanging through it.
    let long = match s.collar {
        3 => 10.5,
        4 => 15.,
        _ => 12.5,
    };
    front.o.1 = front.o.1.max(1.5);
    let room = ((front.o.1 - 1.5) / long).clamp(0., 1.);
    let front = front.sub(V(0., 0., 0.), Rot::x(-(room.acos() - 0.42).max(0.)));
    let flap = 0.10 * (a.phase * 2.).cos() * a.run + a.sway.2 * 0.05;
    if s.collar == 4 {
        // A kerchief that hangs down in one point.
        for i in 0..=22 {
            let t = i as f32 / 22.;
            let w = 11.5 * open * (1. - t).powf(0.85) + 0.7;
            let at = V(0., 1.5 - 16. * open * t, 0.6 + 1.6 * (PI * t).sin());
            sc.blob(front, at, V(w, 1.3, 1.5), Mat::Dots, BOW);
        }
        return;
    }
    let bows: &[f32] = if s.collar == 3 { &[] } else { &[-1., 1.] };
    for &e in bows {
        // Each half is a long leaf, narrow at the knot, full in the middle
        // and drawn to a point.
        let f = front.sub(V(e * 0.8, 0., 0.), Rot::z(e * (0.86 + flap)));
        let len = 16.5 * open;
        for i in 0..=24 {
            let t = i as f32 / 24.;
            let w = 0.9 + 4.3 * (PI * t.powf(0.80)).sin().max(0.).powf(0.85) + 0.7 * (1. - t);
            let bow = 1.5 * (PI * t).sin();
            let b = sc.blob(
                f,
                V(e * -0.9 * (PI * t).sin(), -len * t, bow),
                V(w, 1.4, 1.3),
                cloth,
                BOW,
            );
            b.rest = V(b.rest.0 + e * 30., b.rest.1 + 1.5, 0.);
        }
    }
    if s.collar < 3 {
        sc.blob(front, V(0., -0.4, 1.2), V(2.2, 2., 1.7), cloth, BOW)
            .rest = V(3., 2., 0.);
    }
    // Gold triangle loop.
    let gold = Mat::Solid(GOLD);
    let swing = front.sub(V(0., -0.4, 3.2), Rot::z(-sway * 1.6 + a.sway.1 * 1.5));
    for (p, q) in [
        (V(0., 0.4, 0.), V(-1.5, -3., 0.5)),
        (V(0., 0.4, 0.), V(1.5, -3., 0.5)),
        (V(-1.5, -3., 0.5), V(1.5, -3., 0.5)),
    ] {
        sc.rod(swing, p, q, 0.5, 0.5, gold, BOW);
    }
    if s.collar == 3 {
        // One big bell instead of the bow.
        let bell = swing.sub(V(0., -6., 0.8), Rot::ID);
        sc.ball(bell, V(0., 0., 0.), 4.4, gold, BELL);
        let shine = Mat::Solid(0xfff3c4);
        sc.blob(bell, V(-1.4, 1.5, 3.4), V(1.2, 1., 0.9), shine, BELL);
        let slot = Mat::Solid(GOLD_DARK);
        sc.blob(bell, V(0., -1.6, 3.4), V(2.8, 0.6, 1.1), slot, BELL);
        return;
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

/// A plain red band with a big steel ring, two thin split rings and a coffee
/// cup in a metal frame. After the collar of a real white husky.
/// How far it hangs down.
const TAG: f32 = 19.;
fn latte(sc: &mut Scene, ring: Frame3, r: f32, level: V, a: &Act) {
    let (red, dark) = (Mat::Solid(0xb52a40), Mat::Solid(0x3a2b30));
    for i in 0..36 {
        let t = i as f32 / 36. * TAU;
        let f = ring.sub(V(t.sin() * r, 0., t.cos() * r), Rot::y(t));
        sc.blob(f, V(0., 0., 0.), V(1.9, 2.2, 1.2), red, BOW);
        // The dark lining looks out at the top.
        sc.blob(f, V(0., 1.7, -0.3), V(1.9, 1.1, 1.), dark, BOW);
    }
    let open = 1. - smooth(a.curl * 1.4);
    let sway = a.sway.1 * 1.5
        + (a.phase * 2.).sin() * 0.16 * a.run.max(a.walk * 0.5)
        + (a.t * 2.3).sin() * 0.03;
    let up = V(0., 1., 0.);
    let mut front = Frame3 {
        o: ring.at(V(0., -1.4, r + 1.4)),
        m: Rot(level, up, level.cross(up)),
    }
    .sub(
        V(0., 0., 0.),
        Rot::z(sway).then(Rot::x(-0.36 + a.sway.0 * 0.7 - a.sway.2 * 0.05)),
    );
    // With the head down, it slides forward over the floor.
    front.o.1 = front.o.1.max(1.5);
    let room = ((front.o.1 - 1.5) / TAG).clamp(0., 1.);
    let front = front.sub(V(0., 0., 0.), Rot::x(-(room.acos() - 0.36).max(0.)));
    let (steel, shade) = (Mat::Solid(0xc9d0d6), Mat::Solid(0x7f8890));
    let hoop = |sc: &mut Scene, f: Frame3, wide: f32, high: f32, thick: f32, mat: Mat| {
        for i in 0..22 {
            let t = i as f32 / 22. * TAU;
            sc.ball(f, V(t.sin() * wide, t.cos() * high, 0.), thick, mat, BELL);
        }
    };
    hoop(
        sc,
        front.sub(V(0., -2.2, 1.2), Rot::y(0.35)),
        2.7,
        3.3,
        0.8,
        steel,
    );
    if open < 0.3 {
        return;
    }
    let low = front.sub(V(0., -5.8, 1.6), Rot::z(sway * 0.5));
    hoop(
        sc,
        low.sub(V(0.3, 0., 0.), Rot::y(-0.5)),
        2.,
        2.,
        0.42,
        shade,
    );
    hoop(
        sc,
        low.sub(V(-0.3, -0.2, 0.3), Rot::y(0.6)),
        2.,
        2.,
        0.42,
        shade,
    );
    // The cup narrows toward the bottom, and the lid stands out a little.
    let cup = low.sub(V(0., -14.1, 0.8), Rot::z(-sway * 0.4));
    let high = 11.6;
    hoop(
        sc,
        cup.sub(V(0., high + 0.7, 0.), Rot::ID),
        1.2,
        1.2,
        0.5,
        steel,
    );
    let n = 26;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let lid = smooth((t - 0.78) * 20.) * (1. - 0.6 * smooth((t - 0.91) * 14.));
        let wide = 2.75 + 0.75 * t + 0.5 * lid;
        let at = V(0., high * t, 0.);
        let b = sc.blob(cup, at, V(wide, 0.6, 0.85), Mat::Latte, BELL);
        b.rest = V(0., t, 0.);
        b.scale = V(1. / wide, 1. / high, 1.);
    }
}

pub fn hat(sc: &mut Scene, kind: usize, h: Frame3, a: &Act) {
    let bob = (a.phase * 2.).cos() * a.run;
    // How loosely each one sits.
    let loose = [
        0f32, 0.12, 0.3, 0.9, 0.2, 1.3, 0.55, 0.8, 0.2, 0.5, 0.35, 0.2,
    ][kind.min(11)];
    let own = h;
    let h = h
        .sub(
            V(0., 12. + a.sway.2.max(0.) * loose.min(0.6), 0.),
            Rot::x(a.sway.0 * loose).then(Rot::z(a.sway.1 * loose)),
        )
        .sub(V(0., -12., 0.), Rot::ID);
    // Soft tips swing further than the rest.
    let tip = Rot::x(a.sway.0 * 1.2 - 0.05 * bob).then(Rot::z(a.sway.1 * 1.4));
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
                let lean = Rot::x(-0.16 - 0.18 * bob + a.sway.0 * 0.8)
                    .then(Rot::z(-sign * 0.17 + a.sway.1 * 0.8));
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
            sc.blob(h, V(0., 11.5, -1.), V(13.6, 13.4, 14.), Mat::Straw, HAT)
                .keep = Some(|p| p.1 > 10.);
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
                let red = Mat::Solid(YARN);
                sc.rod(
                    own,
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
        8 => {
            // Ribbed beanie with a folded brim and a bobble.
            sc.blob(h, V(0., 10., -1.4), V(16.4, 14.6, 15.8), Mat::Knit, HAT)
                .keep = Some(|p| p.1 > 9.5);
            for i in 0..48 {
                let t = i as f32 / 48. * TAU;
                let (s, c) = t.sin_cos();
                let at = V(s * 17.2, 11.4 - 0.9 * c, c * 16.2 - 1.2);
                let tone = [0xf6e7cf, 0xeed9bb][i / 2 % 2];
                sc.blob(
                    h.sub(at, Rot::y(t)),
                    V(0., 0., 0.),
                    V(1.7, 3.1, 1.9),
                    Mat::Solid(tone),
                    TOP,
                );
            }
            let f = h.sub(V(0., 23., -1.4), tip);
            for i in 0..14 {
                let t = i as f32 * 2.4;
                let y = i as f32 / 13. * 2. - 1.;
                let r = (1. - y * y).sqrt() * 2.6;
                let at = V(t.cos() * r, 3.4 + y * 2.6, t.sin() * r);
                sc.ball(f, at, 2.3, Mat::Solid(0xf6e7cf), BELL);
            }
        }
        9 => {
            // Wizard hat with a wide brim and a bent tip.
            let f = h.sub(V(0., 14.6, -0.5), Rot::x(-0.12).then(Rot::z(-0.06)));
            sc.blob(
                f,
                V(0., 0., 0.),
                V(18.5, 1.5, 17.5),
                Mat::Solid(0x5a4b86),
                HAT,
            );
            sc.blob(
                f,
                V(0., 2.6, 0.),
                V(11.4, 1.9, 11.4),
                Mat::Solid(0xf5cf62),
                TOP,
            );
            let mut at = f.sub(V(0., 2.5, 0.), Rot::ID);
            let bend = Rot::z(-0.055 + a.sway.1 * 0.09).then(Rot::x(-0.02 + a.sway.0 * 0.09));
            for i in 0..=22 {
                let t = i as f32 / 22.;
                let r = 10.6 * (1. - t).powf(0.9) + 0.9;
                let b = sc.blob(at, V(0., 0., 0.), V(r, 1.5, r), Mat::Night, HAT);
                b.rest = V(0., 25. * t, 0.);
                at = at.sub(V(0., 1.12, 0.), bend);
            }
        }
        10 => {
            // A ring of daisies on green stems.
            for i in 0..40 {
                let t = i as f32 / 40. * TAU;
                let at = V(t.sin() * 16.2, 11.6 - 1.4 * t.cos(), t.cos() * 15. - 0.6);
                sc.ball(h, at, 1.3, Mat::Solid(0x7fb35a), HAT);
            }
            for i in 0..9 {
                let t = i as f32 / 9. * TAU;
                let at = V(t.sin() * 16.8, 12. - 1.4 * t.cos(), t.cos() * 15.6 - 0.6);
                let f = h.sub(at, Rot::y(t).then(Rot::x(-0.35)));
                let petal = Mat::Solid([0xfffaee, 0xf9c9cf, 0xfffaee][i % 3]);
                for n in 0..6 {
                    let (s, c) = (n as f32 / 6. * TAU + t).sin_cos();
                    sc.blob(f, V(s * 2.9, c * 2.9, 0.8), V(1.9, 1.9, 1.), petal, TOP);
                }
                sc.blob(
                    f,
                    V(0., 0., 1.8),
                    V(1.6, 1.6, 1.1),
                    Mat::Solid(0xf2bd3f),
                    BELL,
                );
            }
        }
        11 => {
            // Santa hat. The tail flops over to one side.
            for i in 0..30 {
                let t = i as f32 / 30. * TAU;
                let (s, c) = t.sin_cos();
                let r = 3.1 + 0.3 * (i as f32 * 2.1).sin();
                let at = V(s * 15.4, 12.4 - 1.2 * c, c * 14.6 - 1.);
                sc.ball(h, at, r, Mat::Solid(CREAM), TOP);
            }
            let mut at = h.sub(V(0., 12.5, -1.), Rot::x(-0.1));
            let bend = Rot::z(-0.115 + a.sway.1 * 0.12).then(Rot::x(a.sway.0 * 0.1));
            for i in 0..=20 {
                let t = i as f32 / 20.;
                let r = 14.4 * (1. - t).powf(0.75) + 1.9;
                let b = sc.blob(at, V(0., 0., 0.), V(r, 2.4, r), Mat::Santa, HAT);
                b.rest = V(0., 26. * t, 0.);
                at = at.sub(V(0., 1.42, 0.), bend);
            }
            sc.ball(at, V(0., 1.6, 0.), 3.9, Mat::Solid(CREAM), BELL);
        }
        _ => {}
    }
}
