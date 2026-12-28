//! Offline contact sheets and the motion study, drawn by the shipping code.
use crate::{draw::*, figure::Act, model::*, pet, toys};
use std::io::Write;
use tiny_skia::Pixmap;

fn rest(yaw: f32) -> Act {
    Act {
        yaw,
        tap: 9.,
        past: 9.,
        startle: 9.,
        ball: (yaw.sin() * 50., yaw.cos() * 50.),
        // A moment with open eyes.
        t: 1.6,
        ..Act::default()
    }
}
fn sheet(name: &str, cols: usize, cell: (f32, f32), k: f32, list: &[(Settings, Act)]) {
    let rows = list.len().div_ceil(cols);
    let mut pix =
        Pixmap::new((cell.0 * cols as f32) as u32, (cell.1 * rows as f32) as u32).unwrap();
    pix.fill(color(0xb5d3dc));
    for (i, (s, a)) in list.iter().enumerate() {
        let foot = (
            (i % cols) as f32 * cell.0 + cell.0 * 0.5,
            (i / cols) as f32 * cell.1 + cell.1 * 0.78,
        );
        let a = &Act {
            wag: (a.t * 6., crate::dog::joy(a)),
            ..*a
        };
        pet::pet(&mut pix, *s, a, foot, k);
    }
    pix.save_png(format!("target/{name}.png")).unwrap();
}
fn with(pet: usize, hat: usize) -> Settings {
    Settings {
        pet,
        hat,
        ..Settings::default()
    }
}

#[test]
fn turnaround() {
    let mut v = vec![];
    for pet in [0, 3] {
        for i in 0..8 {
            v.push((
                Settings {
                    collar: (pet == 0) as usize,
                    ..with(pet, 0)
                },
                rest(i as f32 * 0.7854),
            ));
        }
    }
    sheet("turn", 4, (400., 400.), 2.8, &v);
}
#[test]
fn actions() {
    let mut v = vec![];
    for pet in [0, 3] {
        for i in 0..6 {
            v.push((
                with(pet, 0),
                Act {
                    run: 1.,
                    phase: i as f32 * 1.0472,
                    ..rest(1.25)
                },
            ));
        }
        let y = -0.55;
        v.push((with(pet, 0), Act { sit: 1., ..rest(y) }));
        v.push((
            with(pet, 0),
            Act {
                sit: 1.,
                wash: 1.,
                ..rest(y)
            },
        ));
        v.push((
            with(pet, 0),
            Act {
                tap: 0.09,
                left: false,
                ..rest(y)
            },
        ));
        v.push((
            with(pet, 0),
            Act {
                tap: 0.18,
                left: true,
                ..rest(y)
            },
        ));
        v.push((
            with(pet, 0),
            Act {
                lie: 1.,
                doze: 1.,
                sit: 1.,
                ..rest(y)
            },
        ));
        v.push((
            with(pet, 0),
            Act {
                tumble: 0.5,
                ..rest(y)
            },
        ));
    }
    sheet("acts", 6, (330., 300.), 2., &v);
}
/// Every reaction and trick at its most telling moment.
#[test]
fn moods() {
    use crate::figure::Antic::*;
    let mut v = vec![];
    for pet in [0, 3] {
        let y = -0.55;
        let base = rest(y);
        v.extend([
            (
                with(pet, 0),
                Act {
                    tumble: 0.88,
                    dizzy: 1.,
                    ..rest(0.3)
                },
            ),
            (
                with(pet, 0),
                Act {
                    tumble: 0.4,
                    dizzy: 1.,
                    ..rest(0.3)
                },
            ),
            (with(pet, 0), Act { dizzy: 0.7, ..base }),
            (with(pet, 0), Act { love: 1., ..base }),
            (
                with(pet, 0),
                Act {
                    meow: 0.7,
                    ..rest(-0.9)
                },
            ),
            (
                with(pet, 0),
                Act {
                    load: 1.,
                    sit: 1.,
                    ..base
                },
            ),
            (
                with(pet, 0),
                Act {
                    drag: 1.,
                    run: 1.,
                    phase: 0.8,
                    ..rest(-1.4)
                },
            ),
            (
                with(pet, 0),
                Act {
                    drag: 1.,
                    walk: 1.,
                    phase: 2.8,
                    ..rest(0.5)
                },
            ),
            (
                with(pet, 0),
                Act {
                    curl: 1.,
                    spin: 0.2,
                    ..rest(-1.)
                },
            ),
            (
                with(pet, 0),
                Act {
                    curl: 1.,
                    spin: 2.4,
                    ..rest(-1.)
                },
            ),
            (
                with(pet, 0),
                Act {
                    tap: 0.11,
                    both: true,
                    ..base
                },
            ),
            (
                with(pet, 0),
                Act {
                    tap: 0.2,
                    both: true,
                    ..base
                },
            ),
            (
                with(pet, 0),
                Act {
                    antic: Push,
                    at: 0.5,
                    ..base
                },
            ),
            (
                with(pet, 0),
                Act {
                    antic: Pounce,
                    at: 0.5,
                    ..base
                },
            ),
            (
                with(pet, 0),
                Act {
                    antic: Pounce,
                    at: 0.92,
                    ..rest(-1.1)
                },
            ),
            (
                with(pet, 0),
                Act {
                    antic: Pounce,
                    at: 1.2,
                    ..base
                },
            ),
            (
                with(pet, 0),
                Act {
                    antic: Stretch,
                    at: 0.9,
                    ..rest(-1.1)
                },
            ),
            (
                with(pet, 0),
                Act {
                    sit: 1.,
                    scratch: 1.,
                    ..base
                },
            ),
            (
                with(pet, 0),
                Act {
                    sit: 1.,
                    yawn: 1.,
                    ..base
                },
            ),
            (
                with(pet, 0),
                Act {
                    brake: 1.,
                    ..rest(1.3)
                },
            ),
        ]);
    }
    sheet("moods", 10, (330., 330.), 1.9, &v);
}
/// The fall, frame by frame.
#[test]
fn knockout() {
    let mut v = vec![];
    for (pet, yaw) in [(0, -1.25), (0, 1.25), (3, -1.25)] {
        for i in 0..8 {
            let t = [0.06, 0.2, 0.33, 0.38, 0.5, 0.75, 0.93, 0.98][i];
            v.push((
                with(pet, 0),
                Act {
                    tumble: 1. - t,
                    dizzy: 1.,
                    t,
                    ..rest(yaw)
                },
            ));
        }
    }
    for i in 0..8 {
        v.push((
            with(0, 0),
            Act {
                curl: 1.,
                spin: i as f32 * 0.785,
                ..rest(-1.)
            },
        ));
    }
    sheet("knockout", 8, (330., 330.), 2., &v);
}
#[test]
fn wardrobe() {
    let mut v = vec![];
    for yaw in [0.35, 1.5, 2.9] {
        for hat in 1..8 {
            v.push((with(0, hat), rest(yaw)));
        }
    }
    sheet("hats", 7, (290., 330.), 2.2, &v);
}

/// Everything there is to pick, and the smaller signs of life.
#[test]
fn catalog() {
    use crate::figure::Antic::*;
    let mut v = vec![];
    for yaw in [0.4, -0.7, 2.5] {
        for pet in 0..WHITE_HUSKY {
            v.push((with(pet, 0), rest(yaw)));
        }
    }
    for i in 0..8 {
        let collar = [2, 3, 4, 5, 2, 3, 4, 5][i];
        let s = Settings {
            collar,
            ..with([0, 1, 2, 3, 6, 5, 4, 7][i], 0)
        };
        v.push((s, rest(if i < 4 { 0.35 } else { -1.3 })));
    }
    for yaw in [0.35, 1.5] {
        for i in 0..8 {
            v.push((with([0, 3][i / 4], 8 + i % 4), rest(yaw)));
        }
    }
    let base = rest(-0.55);
    let sit = Act { sit: 1., ..base };
    for pet in [0, 3] {
        for t in [2.9, 1.] {
            let wash = Act { wash: 1., t, ..sit };
            v.push((with(pet, 0), wash));
        }
        let more = [
            Act {
                scratch: 1.,
                t: 1.2,
                ..sit
            },
            Act {
                antic: Stretch,
                at: 0.7,
                ..base
            },
            Act {
                curious: 1.,
                ..base
            },
            Act { typing: 1., ..sit },
            Act {
                meow: 0.7,
                say: Say::Hush,
                ..base
            },
            Act {
                meow: 0.7,
                say: Say::Note,
                ..base
            },
        ];
        v.extend(more.map(|a| (with(pet, 0), a)));
    }
    sheet("catalog", 8, (300., 330.), 1.9, &v);
}
/// The dogs from all sides and in every mood.
#[test]
fn dogs() {
    use crate::figure::Antic::*;
    let own = |pet: usize| Settings {
        collar: if pet == WHITE_HUSKY { LATTE } else { BOWTIE },
        ..with(pet, 0)
    };
    let mut v = vec![];
    for pose in [
        rest(0.4),
        rest(-1.2),
        rest(2.6),
        Act {
            sit: 1.,
            ..rest(-0.55)
        },
        Act {
            sit: 1.,
            lie: 1.,
            doze: 1.,
            ..rest(-0.6)
        },
    ] {
        v.extend(KINDS[1].1.iter().map(|p| (own(*p), pose)));
    }
    sheet("dogs", 8, (300., 320.), 2., &v);

    let y = -0.7;
    let base = rest(y);
    let sit = Act { sit: 1., ..base };
    let near = Act {
        ball: (y.sin() * 38., y.cos() * 38.),
        ..base
    };
    let word = |say, meow| Act { meow, say, ..base };
    let list = [
        Act { tap: 0.08, ..near },
        Act {
            tap: 0.17,
            left: true,
            ..near
        },
        Act {
            tap: 0.8,
            hold: true,
            ..near
        },
        Act { dig: 1., ..near },
        Act {
            tap: 0.11,
            both: true,
            ..near
        },
        Act {
            tap: 0.2,
            both: true,
            ..near
        },
        Act {
            drag: 1.,
            walk: 1.,
            phase: 0.8,
            ..rest(-1.4)
        },
        Act {
            curl: 1.,
            spin: 0.6,
            way: 1.,
            ..base
        },
        Act {
            curl: 1.,
            spin: -2.4,
            way: -1.,
            ..base
        },
        Act {
            curl: 1.,
            aside: true,
            spin: 1.2,
            way: 1.,
            ..rest(1.4)
        },
        Act {
            curl: 1.,
            aside: true,
            spin: 3.,
            way: 1.,
            ..rest(1.4)
        },
        word(Say::Meow, 1.1),
        word(Say::Chirp, 1.09),
        word(Say::Note, 0.6),
        word(Say::Hush, 0.7),
        Act {
            curious: 1.,
            ..rest(-1.1)
        },
        Act { typing: 1., ..sit },
        Act { load: 1., ..sit },
        Act { love: 1., ..base },
        Act {
            love: 1.,
            belly: 1.,
            ..rest(-1.1)
        },
        Act {
            tumble: 0.85,
            dizzy: 1.,
            ..rest(0.4)
        },
        Act {
            tumble: 0.4,
            dizzy: 1.,
            ..rest(0.4)
        },
        Act { dizzy: 0.7, ..base },
        Act {
            brake: 1.,
            ..rest(1.3)
        },
        Act { wash: 1., ..sit },
        Act { scratch: 1., ..sit },
        Act { yawn: 1., ..sit },
        Act {
            settle: 0.5,
            sit: 1.,
            ..base
        },
        Act {
            antic: Push,
            at: 0.5,
            ..near
        },
        Act {
            antic: Pounce,
            at: 0.5,
            ..base
        },
        Act {
            antic: Pounce,
            at: 0.92,
            ..rest(-1.1)
        },
        Act {
            antic: Stretch,
            at: 0.9,
            ..rest(-1.1)
        },
        Act {
            run: 1.,
            phase: 0.2,
            ..rest(1.3)
        },
        Act {
            run: 1.,
            phase: 3.1,
            ..rest(1.3)
        },
        Act {
            walk: 1.,
            phase: 1.,
            ..rest(1.3)
        },
        Act {
            startle: 0.15,
            ..base
        },
    ];
    for pet in [WHITE_HUSKY, WHITE_HUSKY + 1] {
        let v: Vec<_> = list.iter().map(|a| (own(pet), *a)).collect();
        sheet(&format!("dog{pet}"), 9, (300., 320.), 1.9, &v);
    }
    let mut v = vec![];
    for pet in [WHITE_HUSKY, WHITE_HUSKY + 1] {
        for a in [rest(0.35), rest(-0.7), sit, rest(1.4)] {
            v.push((own(pet), a));
        }
    }
    sheet("models", 4, (560., 700.), 5., &v);
    let hats: Vec<_> = (0..HATS.len())
        .flat_map(|hat| [(with(8, hat), rest(0.4)), (with(9, hat), rest(-0.5))])
        .collect();
    sheet("doghats", 8, (300., 330.), 2., &hats);
}
/// The way into a nap as it really plays, and the nap from all sides.
#[test]
fn naps() {
    use crate::model::{Chase, Pt};
    let own = |pet: usize| Settings {
        collar: if pet == WHITE_HUSKY { LATTE } else { BOWTIE },
        ..with(pet, 0)
    };
    let mut v = vec![];
    for pet in [WHITE_HUSKY, WHITE_HUSKY + 1, WHITE_HUSKY + 4] {
        let mut c = Chase::default();
        (c.pet, c.toy, c.top) = (pet, true, Some(700.));
        for i in 0..150 + 24 * 24 {
            c.step(1. / 60., Pt(400., 400.), Pt(1440., 900.), 72., false, false);
            if i >= 150 && i % 24 == 6 {
                v.push((own(pet), c.act));
            }
        }
    }
    sheet("naps", 12, (240., 250.), 1.6, &v);
    let mut v = vec![];
    for pet in KINDS[1].1.iter().copied() {
        for i in 0..8 {
            let nap = Act {
                sit: 1.,
                lie: 1.,
                doze: 1.,
                settle: 1.,
                ..rest(i as f32 * 0.7854)
            };
            v.push((own(pet), nap));
        }
    }
    for (pet, collar) in [(0, 6), (0, 4), (5, 3), (6, 1), (9, 6), (9, 3)] {
        for i in 0..8 {
            let nap = Act {
                sit: 1.,
                lie: 1.,
                doze: 1.,
                ..rest(i as f32 * 0.7854)
            };
            let s = Settings {
                collar,
                ..with(pet, 0)
            };
            v.push((s, nap));
        }
    }
    sheet("asleep", 8, (300., 260.), 2.2, &v);
}
/// Nothing around the neck hangs through the floor, and no part of the body
/// jumps on the way into a nap and out of it.
#[test]
fn naps_are_soft() {
    use crate::{
        figure::build,
        model::{Chase, Pt},
    };
    for pet in 0..PETS.len() {
        for collar in 1..COLLARS.len() {
            let s = Settings {
                collar,
                ..with(pet, 0)
            };
            let nap = Act {
                sit: 1.,
                lie: 1.,
                doze: 1.,
                ..rest(0.)
            };
            let scene = build(s, &nap).0;
            let neck = scene.blobs.iter().filter(|b| b.group >= 12);
            let low = neck.map(|b| b.c.1).fold(f32::MAX, f32::min);
            // The band itself may sink into the fur a little.
            assert!(low > -3.5, "{pet} {collar} {low}");
        }
        let mut c = Chase::default();
        (c.pet, c.toy, c.top) = (pet, true, Some(700.));
        let (mut last, mut most) = (vec![], [(0f32, 0); 2]);
        for i in 0..1200 {
            let at = Pt(if i < 960 { 400. } else { 401. }, 400.);
            c.step(1. / 120., at, Pt(1440., 900.), 72., false, false);
            let now: Vec<_> = build(with(pet, 0), &c.act)
                .0
                .blobs
                .iter()
                .map(|b| b.c)
                .collect();
            if i > 360 && last.len() == now.len() {
                let far = now
                    .iter()
                    .zip(&last)
                    .map(|(a, b): (&crate::rig::V, &crate::rig::V)| (*a - *b).len());
                let far = far.fold(0., f32::max);
                let most = &mut most[(i >= 960) as usize];
                if far > most.0 {
                    *most = (far, i);
                }
            }
            last = now;
        }
        // At 120 steps a second, so that a jump stands out from a fast move.
        assert!(most[0].0 < 14. && most[1].0 < 18., "{pet} {most:?}");
    }
}
/// A tail swings calmly in every mood, no matter how long the app has run.
#[test]
fn tails_do_not_shiver() {
    use crate::model::{Chase, Pt};
    for (pet, old) in [(8, 0.), (9, 0.), (9, 3000.), (10, 40000.)] {
        let mut c = Chase::default();
        (c.pet, c.toy, c.top) = (pet, true, Some(700.));
        c.act.t = old;
        let (mut last, mut turns, mut way, mut most) = (0f32, vec![], 0., 0f32);
        for i in 0..120 * 24 {
            let s = i as f32 / 120.;
            // Resting, walking, clicking, holding, dragging and a gentle shake.
            let x = match s {
                s if s < 6. => 400.,
                s if s < 9. => 400. + 60. * (s - 6.),
                s if s < 16. => 580.,
                s if s < 19. => 580. + 60. * (s - 16.),
                s => 760. + 25. * ((s - 19.) * 15.7).sin(),
            };
            let down = (9. ..11.).contains(&s) && s.fract() < 0.1 || (12. ..19.).contains(&s);
            c.step(1. / 120., Pt(x, 400.), Pt(1440., 900.), 72., down, false);
            let swing = c.act.wag.0.sin();
            // The clock itself has no say in it.
            let side = |t: f32| {
                let dog = crate::dog::breed(pet).unwrap();
                crate::dog::pose(dog, &Act { t, ..c.act }).tail_side
            };
            if c.act.wash == 0. {
                assert!((side(3.) - side(903.7)).abs() < 0.001, "{pet} {s}");
            }
            if (swing - last) * way < 0. {
                turns.push(s);
            }
            if swing != last {
                way = swing - last;
            }
            most = most.max(way.abs() * 120.);
            last = swing;
        }
        // Two turns make one wag, and nobody wags more than 1.5 times a second.
        assert!(
            turns.windows(4).all(|t| t[3] - t[0] > 0.95),
            "{pet} {turns:?}"
        );
        assert!(
            turns.len() > 36 && most < 9.5,
            "{pet} {} {most}",
            turns.len()
        );
    }
}
/// No ear, hat or bubble may reach the edge of the picture it is drawn on.
#[test]
fn nothing_is_cut_off() {
    use crate::figure::Antic::{Pounce, Stretch};
    let base = rest(0.);
    let mut poses = vec![
        Act {
            sit: 1.,
            load: 1.,
            ..base
        },
        Act {
            sit: 1.,
            yawn: 1.,
            ..base
        },
        Act {
            love: 1.,
            t: 1.24,
            ..base
        },
        Act {
            love: 1.,
            startle: 0.15,
            ..base
        },
        Act { meow: 0.7, ..base },
        Act {
            meow: 0.7,
            sit: 1.,
            ..base
        },
        Act {
            meow: 0.7,
            startle: 0.15,
            ..base
        },
        Act {
            meow: 0.7,
            curious: 1.,
            love: 1.,
            ..base
        },
        Act { dizzy: 1., ..base },
        Act {
            tap: 0.11,
            both: true,
            ..base
        },
        Act { tap: 0.09, ..base },
        Act {
            tap: 0.17,
            left: true,
            ..base
        },
        Act {
            antic: Pounce,
            at: 0.92,
            ..base
        },
        Act {
            antic: Stretch,
            at: 0.9,
            ..base
        },
        Act { brake: 1., ..base },
        Act {
            drag: 1.,
            walk: 1.,
            ..base
        },
        Act {
            sit: 1.,
            lie: 1.,
            doze: 1.,
            ..base
        },
        Act {
            sit: 1.,
            wash: 1.,
            ..base
        },
        Act {
            sway: (0.55, 0.55, 6.),
            ..base
        },
        // The dogs have some of their own.
        Act {
            love: 1.,
            belly: 1.,
            ..base
        },
        Act { dig: 1., ..base },
        Act {
            hold: true,
            tap: 0.8,
            ..base
        },
        Act {
            sit: 1.,
            settle: 0.4,
            ..base
        },
    ];
    for i in 0..12 {
        let u = i as f32 / 12.;
        poses.push(Act {
            tumble: 1. - u * 0.99,
            dizzy: 1.,
            ..base
        });
        poses.push(Act {
            run: 1.,
            phase: u * 6.283,
            ..base
        });
        for aside in [false, true] {
            poses.push(Act {
                curl: 1.,
                spin: u * 6.283,
                way: 1.,
                aside,
                ..base
            });
        }
    }
    let k = 0.6;
    let mut slot = None;
    let mut tight = [f32::MAX; 4];
    for hat in 0..HATS.len() {
        for pet in [0, 3, 8, 9, 12, 15] {
            for a in &poses {
                for i in 0..8 {
                    let yaw = i as f32 * 0.7854;
                    let (pix, foot) = pet::sprite(&mut slot, k);
                    let ball = (yaw.sin() * 45., yaw.cos() * 45.);
                    let wag = (yaw * 2., crate::dog::joy(a));
                    pet::pet(
                        pix,
                        with(pet, hat),
                        &Act {
                            yaw,
                            ball,
                            wag,
                            ..*a
                        },
                        foot,
                        k,
                    );
                    let (w, h) = (pix.width() as usize, pix.height() as usize);
                    let ink = |x: usize, y: usize| pix.data()[(y * w + x) * 4 + 3] > 3;
                    let row = |y: usize| (0..w).any(|x| ink(x, y));
                    let col = |x: usize| (0..h).any(|y| ink(x, y));
                    let free = [
                        (0..w).position(col).unwrap(),
                        (0..h).position(row).unwrap(),
                        (0..w).rev().position(col).unwrap(),
                        (0..h).rev().position(row).unwrap(),
                    ];
                    for (t, f) in tight.iter_mut().zip(free) {
                        *t = t.min(f as f32 / k);
                    }
                    assert!(
                        free.iter().all(|v| *v > 0),
                        "{pet} {hat} {yaw} {free:?} {a:?}"
                    );
                }
            }
        }
    }
    eprintln!("room left, top, right, bottom {tight:?}");
}

/// Matches the rabbit in hand picked reel frames for a side by side check.
#[test]
fn reel_match() {
    let bare = Settings {
        collar: 0,
        ..with(3, 0)
    };
    let list = [
        (
            bare,
            Act {
                run: 1.,
                phase: 0.2,
                ..rest(-1.75)
            },
        ),
        (
            bare,
            Act {
                run: 1.,
                phase: 3.1,
                ..rest(-1.75)
            },
        ),
        (
            bare,
            Act {
                run: 1.,
                phase: 0.1,
                ..rest(1.45)
            },
        ),
        (
            bare,
            Act {
                run: 1.,
                phase: 3.1,
                ..rest(1.0)
            },
        ),
        (
            bare,
            Act {
                run: 1.,
                phase: 0.1,
                ..rest(3.1)
            },
        ),
        (
            bare,
            Act {
                run: 1.,
                phase: 0.3,
                ..rest(-0.1)
            },
        ),
        (bare, rest(-0.45)),
        (
            bare,
            Act {
                tap: 0.09,
                left: false,
                ..rest(-0.3)
            },
        ),
        (
            bare,
            Act {
                tap: 0.17,
                left: true,
                ..rest(-0.45)
            },
        ),
        (bare, rest(-0.75)),
        (
            bare,
            Act {
                sit: 1.,
                wash: 0.4,
                ..rest(-0.6)
            },
        ),
        (
            bare,
            Act {
                sit: 1.,
                lie: 1.,
                doze: 1.,
                ..rest(-0.7)
            },
        ),
    ];
    sheet("match", 12, (165., 165.), 1.24, &list);
}

#[test]
fn closeup() {
    let list = [
        (with(0, 0), rest(0.3)),
        (
            with(0, 0),
            Act {
                sit: 1.,
                ..rest(-0.6)
            },
        ),
        (
            with(0, 1),
            Act {
                sit: 1.,
                ..rest(0.5)
            },
        ),
        (
            with(0, 2),
            Act {
                sit: 1.,
                ..rest(-0.5)
            },
        ),
        (with(0, 3), rest(-0.5)),
        (with(1, 0), rest(0.6)),
        (with(2, 0), rest(-0.6)),
        (
            with(0, 0),
            Act {
                sit: 1.,
                lie: 1.,
                doze: 1.,
                ..rest(-0.6)
            },
        ),
    ];
    sheet("close", 4, (480., 560.), 4., &list);
    // The bunny cleans its cheeks and then one ear.
    let wash = |i: usize| Act {
        sit: 1.,
        wash: 1.,
        ..Act {
            t: 2.6 + i as f32 * 0.35,
            ..rest(0.5)
        }
    };
    let list: Vec<_> = (0..8).map(|i| (with(3, 0), wash(i))).collect();
    sheet("wash", 8, (300., 330.), 2.4, &list);
}
/// Prints the cost of one desktop frame at the default size on a dense display.
#[test]
fn frame_cost() {
    let k = 1.44;
    let mut pix = Pixmap::new(317, 283).unwrap();
    let start = std::time::Instant::now();
    for i in 0..200 {
        pix.data_mut().fill(0);
        let a = Act {
            run: 1.,
            phase: i as f32 * 0.3,
            ..rest(i as f32 * 0.05)
        };
        pet::pet(&mut pix, with(0, 2), &a, (158., 210.), k);
    }
    eprintln!("frame cost {:.2} ms", start.elapsed().as_secs_f32() * 5.);
}

/// The pointer path for the motion study, modeled on the reel.
fn path(t: f32) -> Pt {
    let stops = [
        (0., 560., 330.),
        (0.4, 560., 330.),
        (1.2, 150., 300.),
        (1.7, 130., 170.),
        (2.5, 420., 150.),
        (3.1, 640., 230.),
        (3.6, 600., 350.),
        (4.3, 330., 330.),
        (4.8, 300., 210.),
        (5.5, 470., 300.),
        (14.6, 470., 300.),
        (15.2, 200., 240.),
        (16.0, 330., 300.),
        (16.5, 330., 300.),
        (20.6, 330., 300.),
        (21.2, 520., 250.),
        (21.6, 520., 250.),
        (22.6, 250., 330.),
        (23.4, 420., 370.),
        (24.6, 420., 370.),
        (25.2, 340., 260.),
    ];
    for w in stops.windows(2) {
        let ((a, x, y), (b, u, v)) = (w[0], w[1]);
        if t < b {
            let f = smooth((t - a) / (b - a));
            let shake = if (16.5..17.2).contains(&t) {
                42. * (t * 34.).sin()
            } else {
                0.
            };
            return Pt(x + (u - x) * f + shake, y + (v - y) * f);
        }
    }
    Pt(340., 260.)
}
#[test]
#[ignore = "Write a silent demonstration with ffmpeg"]
fn render_demo() {
    use std::process::{Command, Stdio};
    let mut ff = Command::new("ffmpeg")
        .args("-loglevel error -y -f rawvideo -pix_fmt rgba -s 1440x900 -framerate 60 -i - -an -c:v libx264 -crf 17 -pix_fmt yuv420p -movflags +faststart docs/Chase.mp4".split(' '))
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stream = ff.stdin.take().unwrap();
    let mut chase = Chase::default();
    chase.toy = true;
    chase.top = Settings::default().top();
    let mut motion = toys::Motion::default();
    let mut last = path(0.);
    let mut bg = Pixmap::new(1440, 900).unwrap();
    bg.fill(color(0xb9d6dc));
    let size = 110.;
    for i in 0..1620 {
        let t = i as f32 / 60.;
        let (hat, toy) = match t {
            t if t < 2.5 => (0, 0),
            t if t < 4.3 => (1, 2),
            t if t < 9. => (2, 1),
            t if t < 14.6 => (3, 0),
            _ => (0, 0),
        };
        let m = path(t);
        let tap = [5.9, 6.3, 6.7].iter().any(|b| (*b..b + 0.1).contains(&t));
        // Then a drag, some scrolling and a word at the end.
        let drag = (21.4..23.5).contains(&t);
        if (23.9..24.5).contains(&t) {
            chase.scroll(0., 22.);
        }
        if i == 1530 {
            chase.meow(1);
        }
        chase.step(1. / 60., m, Pt(720., 450.), size, tap || drag, false);
        let mut frame = bg.clone();
        let foot = (chase.pos.0 * 2., chase.pos.1 * 2.);
        pet::pet(
            &mut frame,
            Settings {
                toy,
                ..with(0, hat)
            },
            &chase.act,
            foot,
            size / 50.,
        );
        let mut c = Canvas::new(&mut frame, 2.);
        let at = m + chase.push();
        motion.step(toy, 1. / 60., at - last, !chase.asleep());
        last = at;
        toys::sticker_toy(
            &mut c.at(at.0, at.1, 0.62),
            toy,
            motion.pose(toy, chase.squash()),
        );
        stream.write_all(frame.data()).unwrap();
    }
    drop(stream);
    assert!(ff.wait().unwrap().success());
}
/// Plays with the pets at random for a while, like a lively hand would.
#[cfg(test)]
struct Hand {
    seed: u64,
    at: crate::model::Pt,
    to: crate::model::Pt,
    speed: f32,
    left: f32,
    mode: usize,
    time: f32,
    down: bool,
    text: bool,
}
#[cfg(test)]
impl Hand {
    fn new(seed: usize) -> Self {
        Self {
            seed: seed as u64 + 7,
            at: crate::model::Pt(700., 450.),
            to: crate::model::Pt(0., 0.),
            speed: 0.,
            left: 0.,
            mode: 9,
            time: 0.,
            down: false,
            text: false,
        }
    }
    fn any(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }
    fn play(&mut self, c: &mut crate::model::Chase, dt: f32) {
        use crate::model::Pt;
        self.time += dt;
        self.left -= dt;
        if self.left <= 0. {
            self.mode = (self.any() * 12.) as usize;
            self.left = [0.7, 1.2, 0.5, 1.6, 1.1, 0.25, 0.5, 0.8, 1.5, 6., 0.6, 0.6][self.mode];
            self.to = Pt(40. + self.any() * 1360., 20. + self.any() * 860.);
            self.speed = 200. + 3000. * self.any().powi(2);
            if self.mode == 4 {
                c.meow(1 + (self.any() * 4.) as i32);
            }
            c.link = self.any() < 0.1;
            c.typing = self.mode == 8 && self.any() < 0.5;
            c.load = self.any() < 0.05;
            self.text = self.any() < 0.08;
        }
        c.buttons = 0;
        self.down = false;
        match self.mode {
            0 | 1 | 2 | 10 => {
                let d = self.to - self.at;
                let far = d.len();
                if far > 1. {
                    self.at = self.at + d * ((self.speed * dt).min(far) / far);
                }
            }
            3 => self.at.0 += (self.time * 17.).cos() * 420. * dt,
            5 => c.scroll(0., 5.),
            6 => c.scroll(5., 0.),
            7 => {
                self.down = self.time.fract() * 6. % 1. < 0.4;
                c.buttons = self.down as u8;
            }
            11 => {
                self.down = true;
                c.buttons = 1;
                let d = self.to - self.at;
                let far = d.len();
                if far > 1. {
                    self.at = self.at + d * ((600. * dt).min(far) / far);
                }
            }
            _ => {}
        }
        c.step(dt, self.at, Pt(1440., 900.), 72., self.down, self.text);
    }
}
/// Whatever someone does, a pet that runs somewhere faces that way, and no
/// move cuts into another one. All pets, following and chasing.
#[test]
fn a_lively_hand_breaks_nothing() {
    use crate::{
        dog,
        figure::build,
        model::{dog as is_dog, Chase, Pt},
    };
    use std::f32::consts::{PI, TAU};
    let check = |pet: usize, top: Option<f32>, rate: f32| {
        let (mut hand, mut c) = (Hand::new(pet), Chase::default());
        (c.pet, c.toy, c.top) = (pet, true, top);
        let s = Settings {
            collar: 1 + pet % (COLLARS.len() - 1),
            ..with(pet, 0)
        };
        let (mut was, mut aside, mut last) = (c.pos, 0f32, vec![]);
        for i in 0..(rate * 150.) as usize {
            let from = hand.at;
            hand.play(&mut c, 1. / rate);
            // A paw that reaches for the pointer may leap with it.
            let flick = (hand.at - from).len() > 16.;
            let a = &c.act;
            assert!((0. ..=1440.).contains(&c.pos.0) && (0. ..=900.).contains(&c.pos.1));
            let v = (c.pos - was) * rate;
            was = c.pos;
            // On the ground, where up the page is further than it looks.
            let v = Pt(v.0 / 0.72, v.1 / 0.72 / crate::rig::TILT.sin());
            let turn = dog::breed(pet).map_or(0., |b| dog::pose(b, a).twist);
            let off = a.yaw + turn - v.0.atan2(v.1);
            let off = ((off + PI).rem_euclid(TAU) - PI).abs();
            let far = a.ball.0.hypot(a.ball.1) > 110.;
            let runs = v.len() > 120. && far && a.curl < 0.5;
            aside = if runs && off > 1.1 {
                aside + 1. / rate
            } else {
                0.
            };
            assert!(aside < 0.2, "{pet} {top:?} runs sideways at {i}: {off}");
            let now: Vec<_> = build(s, a).0.blobs.iter().map(|b| b.c).collect();
            assert!(now.iter().all(|c| c.len() < 200.));
            if rate > 100. && i > 5 && !flick && last.len() == now.len() {
                let far = now.iter().zip(&last);
                let far = far.map(|(a, b): (&crate::rig::V, &crate::rig::V)| (*a - *b).len());
                let far = far.fold(0., f32::max);
                assert!(far < 36., "{pet} {top:?} jumps by {far} at {i}: {a:?}");
            }
            last = now;
        }
        assert!(is_dog(pet) || c.act.belly == 0.);
    };
    std::thread::scope(|scope| {
        for pet in 0..PETS.len() {
            scope.spawn(move || {
                check(pet, Some(700.), 120.);
                check(pet, None, 120.);
                check(pet, Some(700.), 30.);
            });
        }
    });
}
/// A dog gets up from a belly rub and shakes off a dizzy spell before it takes
/// a step, and then faces the way it runs. Here the pointer leaves right up the
/// page in the middle of it.
#[test]
fn a_dog_finishes_first() {
    use crate::model::{Chase, Pt};
    for (pet, top, hard) in (8..PETS.len())
        .flat_map(|p| [(p, Some(700.)), (p, None)])
        .flat_map(|(p, t)| [(p, t, false), (p, t, true)])
    {
        let mut c = Chase::default();
        (c.pet, c.toy, c.top) = (pet, true, top);
        let go = |c: &mut Chase, x, y| {
            c.step(1. / 120., Pt(x, y), Pt(1440., 900.), 72., false, false);
        };
        let (wide, fast, mut i) = if hard { (70., 27., 0) } else { (25., 15.7, 0) };
        while c.act.belly < 0.95 && c.act.tumble == 0. {
            go(&mut c, 700. + wide * (i as f32 / 120. * fast).sin(), 800.);
            i += 1;
            assert!(i < 600, "{pet} {hard}");
        }
        assert!((c.act.tumble > 0.) == hard);
        for _ in 0..30 {
            go(&mut c, 700., 800.);
        }
        let (start, mut gone, mut wait) = (c.pos, 0f32, 0);
        for _ in 0..840 {
            let done = c.act.belly < 0.06 && c.act.tumble == 0. && c.act.dizzy < 0.11;
            let x = c.pos.0;
            go(&mut c, x, 60.);
            let far = (c.pos - start).len();
            assert!(done || far < 1.5, "{pet} {hard} leaves early: {far}");
            wait += !done as i32;
            gone = start.1 - c.pos.1;
            if gone > 60. && c.pos.1 > 160. {
                assert!(c.act.yaw.abs() > 2.2, "{pet} {}", c.act.yaw);
            }
        }
        assert!(gone > 300., "{pet} {hard} never leaves");
        // It does not take forever either.
        assert!(wait < if hard { 560 } else { 60 }, "{pet} {hard} {wait}");
    }
}
/// The poses that put a collar to the test.
#[test]
fn collar_poses() {
    let base = rest(0.6);
    let poses = [
        base,
        Act { belly: 0.3, ..base },
        Act { belly: 0.6, ..base },
        Act {
            belly: 1.,
            yaw: 1.1,
            ..base
        },
        Act {
            drag: 1.,
            yaw: 0.9,
            ..base
        },
        Act {
            drag: 1.,
            yaw: -1.4,
            run: 1.,
            phase: 2.,
            ..base
        },
        Act {
            yaw: 3.0,
            run: 1.,
            phase: 1.,
            ..base
        },
        Act {
            yaw: 2.6,
            run: 1.,
            phase: 4.,
            ..base
        },
        Act {
            tumble: 0.4,
            dizzy: 1.,
            ..base
        },
        Act {
            curl: 1.,
            spin: 2.,
            way: 1.,
            ..base
        },
    ];
    let rows = [(8, 6), (9, 1), (10, 4), (12, 3), (15, 5), (0, 1), (3, 2)];
    let (w, h, k) = (260u32, 250u32, 1.5);
    let mut page = Pixmap::new(w * poses.len() as u32, h * rows.len() as u32).unwrap();
    page.fill(crate::draw::color(0xffb9d6dc));
    for (y, (pet, collar)) in rows.into_iter().enumerate() {
        for (x, a) in poses.iter().enumerate() {
            let s = Settings {
                collar,
                ..with(pet, 0)
            };
            let foot = ((x as f32 + 0.5) * w as f32, (y as f32 + 0.75) * h as f32);
            pet::pet(&mut page, s, a, foot, k);
        }
    }
    page.save_png("target/collars.png").unwrap();
}
