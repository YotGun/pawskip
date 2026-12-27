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
        for pet in 0..PETS.len() {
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
        poses.push(Act {
            curl: 1.,
            spin: u * 6.283,
            ..base
        });
    }
    let k = 0.6;
    let mut slot = None;
    let mut tight = [f32::MAX; 4];
    for hat in 0..HATS.len() {
        for pet in [0, 3] {
            for a in &poses {
                for i in 0..8 {
                    let yaw = i as f32 * 0.7854;
                    let (pix, foot) = pet::sprite(&mut slot, k);
                    let ball = (yaw.sin() * 45., yaw.cos() * 45.);
                    pet::pet(pix, with(pet, hat), &Act { yaw, ball, ..*a }, foot, k);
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
