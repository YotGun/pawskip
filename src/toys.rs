//! Flat pointer toys. The artwork is centered on the actual click point.
use crate::{draw::Canvas, model::Pt};
use std::f32::consts::TAU;

const RIM: u32 = 0xfaf2e6;
const INK: u32 = 0x3a2c25;
const SPINS: f32 = 48.;
const BEATS: f32 = 24.;
/// Whole steps of tilt, in degrees.
const LEAN: f32 = 4.;

/// One drawing of a moving toy. Everything is rounded to small steps, so equal
/// poses are equal pictures and nothing is drawn twice.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Pose {
    /// Rolling angle.
    pub spin: u8,
    /// Place in the repeating swim, walk or fall.
    pub beat: u8,
    /// How fast it goes, from 0 to 4.
    pub pace: u8,
    pub right: bool,
    pub tilt: i8,
    /// How far a paw flattens it, from 0 to 10.
    pub press: u8,
}
impl Pose {
    #[cfg(any(windows, test))]
    pub const SIZE: usize = 6;
    #[cfg(any(windows, test))]
    pub fn pack(self) -> [u8; Self::SIZE] {
        [
            self.spin,
            self.beat,
            self.pace,
            self.right as u8,
            self.tilt as u8,
            self.press,
        ]
    }
    #[cfg(any(windows, test))]
    pub fn unpack(b: [u8; Self::SIZE]) -> Self {
        Self {
            spin: b[0],
            beat: b[1],
            pace: b[2],
            right: b[3] != 0,
            tilt: b[4] as i8,
            press: b[5],
        }
    }
    fn wave(self) -> f32 {
        (self.beat as f32 / BEATS * TAU).sin()
    }
}

/// The same angle between -180 and 180 degrees.
fn turn(a: f32) -> f32 {
    (a + 180.).rem_euclid(360.) - 180.
}

/// Turns pointer movement into rolling, walking, swimming or falling.
#[derive(Default)]
pub struct Motion {
    spin: f32,
    beat: f32,
    pace: f32,
    tilt: f32,
    right: bool,
    way: f32,
    /// Recent travel, which fades within a moment.
    head: Pt,
    rest: f32,
    live: f32,
}
impl Motion {
    /// `shift` is the movement in points. Idle motion rests with the pet.
    pub fn step(&mut self, kind: usize, dt: f32, shift: Pt, awake: bool) {
        let ease = |rate: f32| 1. - (-dt * rate).exp();
        let speed = shift.len() / dt;
        let pace = (speed / 420.).min(1.);
        self.pace += (pace - self.pace) * ease(if pace > self.pace { 18. } else { 6. });
        self.live += (awake as u8 as f32 - self.live) * ease(1.5);
        self.head = self.head * (-dt * 9.).exp() + shift;
        let going = self.head.len() > 3.;
        self.rest = if going { 0. } else { self.rest + dt };
        let heading = self.head.1.atan2(self.head.0).to_degrees();
        if matches!(kind, 2 | 3) {
            // These point their nose any way they go. Only when that would put
            // them on their back, they turn around, with the nose in place.
            let ahead = |right: bool| turn(if right { heading } else { 180. - heading });
            if going && ahead(self.right).abs() > 105. {
                self.right = !self.right;
                let nose = turn(180. - self.tilt);
                self.tilt = if nose.abs() <= 105. { nose } else { self.tilt };
            }
        } else {
            // Turn around only after a clear change of direction.
            self.way = (self.way + shift.0).clamp(-6., 6.);
            if self.way.abs() > 5. {
                self.right = self.way > 0.;
            }
        }
        // A ball of yarn rolls without slipping until that would only blur.
        let along = shift.0 + shift.1.abs() * if self.right { 0.7 } else { -0.7 };
        self.spin += (along / 7.3).clamp(-15. * dt, 15. * dt);
        let rate = match kind {
            2 => 4.5 * self.pace,
            3 => 0.8 * self.live + 2.6 * self.pace,
            4 => 0.42 * self.live + 0.35 * self.pace,
            // Two flaps, and a rest with open wings now and then.
            6 => 0.55 * self.live + 2.2 * self.pace,
            _ => 0.,
        };
        self.beat = (self.beat + rate * dt).fract();
        let angle = match kind {
            0 | 7 if going => {
                // The stretch follows the direction of travel and looks the
                // same both ways.
                let near = |a: f32| turn((a - self.tilt) * 2.) * 0.5;
                self.tilt + near(heading)
            }
            2 | 3 if going && self.right => heading,
            2 | 3 if going => turn(180. - heading),
            // The quill leads and the vane trails behind.
            4 if going => heading - 135.,
            6 if going => 26. * self.head.0 / self.head.len(),
            // Short stops do not count.
            0 | 7 => self.tilt,
            _ if self.rest < 0.35 => self.tilt,
            _ => 0.,
        };
        let rate = if going { 11. } else { 4. };
        self.tilt = turn(self.tilt + turn(angle - self.tilt) * ease(rate));
    }
    pub fn pose(&self, kind: usize, squash: f32) -> Pose {
        let turn = |v: f32, n: f32| (v.rem_euclid(1.) * n) as u8;
        // Only what shows on this toy counts, so a still one is drawn once.
        let moves = matches!(kind, 2..=4 | 6);
        let round = matches!(kind, 0 | 7);
        Pose {
            spin: if kind == 1 {
                turn(self.spin / TAU, SPINS)
            } else {
                0
            },
            beat: if moves { turn(self.beat, BEATS) } else { 0 },
            pace: if moves || round {
                (self.pace * 4.).round() as u8
            } else {
                0
            },
            right: (1..4).contains(&kind) && self.right,
            tilt: if matches!(kind, 1 | 5) || (round && self.pace < 0.125) {
                0
            } else {
                (self.tilt / LEAN).round() as i8
            },
            press: (squash * 10.).round() as u8,
        }
    }
}

pub fn toy(p: &mut Canvas, kind: usize, pose: Pose) {
    let w = pose.wave();
    let pace = pose.pace as f32 / 4.;
    let lean = pose.tilt as f32 * LEAN;
    let mut p = p.at(0., 0., 1.);
    let f = pose.press as f32 / 10.;
    p.scale(1. + 0.16 * f, 1. - 0.22 * f);
    if pose.right {
        p.scale(-1., 1.);
    }
    match kind {
        // The plain brown ball from the reel. Speed stretches it a little.
        0 => {
            p.tilt(lean);
            p.scale(1. + 0.15 * pace, 1. - 0.11 * pace);
            p.dot(0., 0., 15., 0x6f5237)
        }
        1 => {
            p.line2("M4 12 Q12 23 20 15 Q24 10 27 14", 3.6, 0xd9606f);
            // Mirrored artwork still has to roll the way it travels.
            let angle = pose.spin as f32 / SPINS * 360.;
            p.tilt(if pose.right { -angle } else { angle });
            p.dot(0., 0., 16.5, 0xe5737f);
            p.line("M-14 5 Q-5-9 11-11", 2.4, 0xc44f60);
            p.line("M-10 12 Q-1-3 15-4", 2.4, 0xc44f60);
            p.line("M-2 15.5 Q4 4 15.5 4", 2.4, 0xc44f60);
            p.line("M-14.5-5 Q-9-12-2-15", 2.4, 0xc44f60);
        }
        2 => {
            p.tilt(-lean);
            let a = pose.beat as f32 / BEATS * TAU;
            let bob = -1.3 * (a * 2.).sin().abs() * pace;
            for (x, off) in [(-12., 0.), (-5., 0.5), (4.5, 0.25), (11., 0.75)] {
                // Four quick feet under a gliding body.
                let b = a + off * TAU;
                let up = 3.4 * (-b.sin()).max(0.) * pace;
                p.ellipse(x + 4.4 * b.cos() * pace, 11.3 - up, 3.1, 2.1, 0xe39a97);
            }
            let mut p = p.at(0., bob, 1.);
            let t = 4. * w * (0.25 + pace);
            p.line2(
                &format!(
                    "M12 5 Q24 {} 25 {} Q26 {} 20 {}",
                    10. + t * 0.4,
                    t,
                    -7. + t,
                    -7. + t
                ),
                3.,
                0xe39a97,
            );
            p.shape(
                "M-21 5 C-17-8-4-14 5-12 C17-10 19 9 8 10.5 C-3 12-17 12-21 5Z",
                0xa9a0b3,
            );
            p.dot(-1., -10., 7., 0xa9a0b3);
            p.dot(-1., -10., 4.2, 0xe9aaa7);
            p.dot(-11.5, 1., 2.3, INK);
            p.dot(-20.5, 4.8, 2.6, 0xd98682);
        }
        3 => {
            // The nose swings against the tail.
            p.tilt(-lean - (3. + 4. * pace) * w);
            let t = (4.5 + 4. * pace) * w;
            let m = t * 0.35;
            p.shape(
                &format!(
                    "M-21 0 C-15-13 1-14 10 {} L20 {} Q23 {} 21.5 {} Q18.5 {t} 21.5 {} Q23 {} 20 {} L10 {} C1 14-15 13-21 0Z",
                    -4. + m, -11. + t, -10. + t, -6. + t, 6. + t, 10. + t, 11. + t, 4. + m
                ),
                0x74b7c6,
            );
            p.line("M-2-7 Q3 0-2 7", 2.4, 0xd8eef0);
            p.line("M4-5 Q8 0 4 5", 2.2, 0xd8eef0);
            p.dot(-12., -2.5, 2.3, INK);
        }
        4 => {
            // Rocks from side to side, lowest in the middle of each swing.
            let mut p = p.at(4.5 * w * (1. - pace), 2.4 * (1. - 2. * w * w), 0.84);
            // Pulled along, it has no time to rock.
            p.tilt(-24. * w * (1. - 0.75 * pace) + lean);
            p.shape("M-15 16 C-23-4-6-21 21-22 C24 2 8 18-15 16Z", 0xe58f9c);
            p.line("M4-12 L-2-3 M13-9 L3 1 M12 0 L-1 7", 2., 0xf6c3c8);
            p.line2("M-21 21 Q-5 4 13-14", 2.8, 0xb8606f);
        }
        6 => {
            // Wings close and open around a still body.
            let a = pose.beat as f32 / BEATS * TAU;
            let open = 0.62 + 0.38 * (a * 2.).cos().max(-0.55) * if a < 3.3 { 1. } else { 0.25 };
            p.tilt(lean);
            let mut p = p.at(0., -1.6 * (1. - open), 1.);
            for side in [-1., 1.] {
                let mut wing = p.at(side * 1.2, 0., 1.);
                wing.scale(side * open, 1.);
                wing.shape("M0 2 C2-9 9-19 18-16 C24-13 19 0 0 3Z", 0xf2a65a);
                wing.shape("M0 2 C10 1 18 5 15 12 C12 18 2 13 0 4Z", 0xe88a5c);
                if wing.border == 0. {
                    wing.dot(13., -10., 3., 0xfbe0a8);
                    wing.dot(9.5, 8., 2.3, 0xfbe0a8);
                }
            }
            p.line("M-1-9 Q-4-15-8-16 M1-9 Q4-15 8-16", 1.5, INK);
            p.shape("M0-10 C3.200-10 3-5 2.600 0 C2.400 6 1.500 12 0 13 C-1.500 12-2.400 6-2.600 0 C-3-5-3.200-10 0-10Z", INK);
        }
        7 => {
            p.tilt(lean);
            p.scale(1. + 0.35 * pace, 1. - 0.16 * pace);
            p.dot(0., 0., 13., 0xf4796f);
            p.dot(0., 0., 8.4, 0xe5362f);
            p.dot(0., 0., 4., 0xffd9d2);
        }
        _ => {
            p.shape("M-10-17 L-10 13 L-3 7 L2 18 L7 16 L2 5 L11 5Z", INK);
            p.shape("M-7.500-10.500 L-7.500 7.500 L-2 3 L3.500 14.500 L4 14.300 L-1.500 2.500 L4.500 2.500Z", RIM);
        }
    }
}
pub fn sticker_toy(p: &mut Canvas, kind: usize, pose: Pose) {
    p.border = 5.2;
    toy(p, kind, pose);
    p.border = 0.;
    toy(p, kind, pose);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::Pixmap;
    fn run(m: &mut Motion, kind: usize, shift: Pt, n: usize) -> Vec<Pose> {
        (0..n)
            .map(|_| {
                m.step(kind, 1. / 60., shift, true);
                m.pose(kind, 0.)
            })
            .collect()
    }
    #[test]
    fn every_toy_moves_in_its_own_way() {
        for kind in 0..8 {
            let mut m = Motion::default();
            let poses = run(&mut m, kind, Pt(5., 0.), 60);
            let mut seen = poses.clone();
            seen.dedup();
            // The arrow never changes. The ball and the dot only stretch.
            assert!(
                if kind == 5 {
                    seen.len() == 1
                } else {
                    seen.len() > [2, 20, 20, 20, 10, 0, 10, 2][kind]
                },
                "{kind}"
            );
            for p in poses {
                assert_eq!(Pose::unpack(p.pack()), p);
            }
            // Asleep, everything comes to rest.
            for _ in 0..600 {
                m.step(kind, 1. / 60., Pt::default(), false);
            }
            let p = m.pose(kind, 0.);
            m.step(kind, 1. / 60., Pt::default(), false);
            assert_eq!(p, m.pose(kind, 0.));
        }
    }
    #[test]
    fn yarn_rolls_the_way_it_goes() {
        for way in [-1., 1.] {
            let mut m = Motion::default();
            run(&mut m, 1, Pt(3. * way, 0.), 10);
            assert!(m.spin * way > 1. && m.right == (way > 0.));
        }
    }
    #[test]
    fn they_point_where_they_go() {
        // Every direction, reached from every other one. The nose of the
        // drawing is on the left, and the picture is mirrored to face right.
        for kind in 2..5 {
            for from in 0..12 {
                let mut m = Motion::default();
                let way = |i: i32| {
                    let a = i as f32 / 12. * TAU;
                    Pt(3. * a.cos(), 3. * a.sin())
                };
                run(&mut m, kind, way(from), 60);
                for to in 0..12 {
                    let p = *run(&mut m, kind, way(to), 60).last().unwrap();
                    let lean = p.tilt as f32 * LEAN;
                    let nose = match (kind, p.right) {
                        (4, _) => lean + 135.,
                        (_, true) => lean,
                        _ => 180. - lean,
                    };
                    let off = turn(nose - to as f32 * 30.).abs();
                    assert!(off <= 5., "{kind} {from} {to}: {off}");
                    // Never upside down.
                    assert!(kind == 4 || lean.abs() <= 108.);
                    run(&mut m, kind, way(from), 60);
                }
            }
            // A slow and uneven hand going straight up does not make it wobble.
            let mut m = Motion::default();
            run(&mut m, kind, Pt(0., -2.), 60);
            let start = m.pose(kind, 0.);
            for i in 0..240 {
                let s = Pt([0., 1., 0., -1.][i % 4] * 0.5, [-1., -1., 0., -1.][i % 4]);
                let p = run(&mut m, kind, s, 1)[0];
                assert!(p.right == start.right && (p.tilt - start.tilt).abs() <= 5);
            }
            // At rest they level out again.
            let p = *run(&mut m, kind, Pt::default(), 240).last().unwrap();
            assert_eq!(p.tilt, 0);
        }
    }
    /// The toys on their way in eight directions.
    #[test]
    fn compass_sheet() {
        let cell = 96u32;
        let mut sheet = Pixmap::new(cell * 8, cell * 8).unwrap();
        for kind in 0..8 {
            for i in 0..8 {
                let a = i as f32 / 8. * TAU;
                let mut m = Motion::default();
                run(&mut m, kind, Pt(6. * a.cos(), 6. * a.sin()), 60);
                let mut pix = Pixmap::new(cell, cell).unwrap();
                sticker(&mut pix, 3., kind, m.pose(kind, 0.));
                for v in 0..cell {
                    for (x, y) in [(v, 0), (0, v), (v, cell - 1), (cell - 1, v)] {
                        assert!(pix.pixel(x, y).unwrap().alpha() < 20, "{kind} is cut off");
                    }
                }
                sheet.draw_pixmap(
                    (i * cell) as i32,
                    kind as i32 * cell as i32,
                    pix.as_ref(),
                    &Default::default(),
                    Default::default(),
                    None,
                );
            }
        }
        sheet.save_png("target/compass.png").unwrap();
    }
    /// All toys through one cycle, and a check that nothing is cut off.
    #[test]
    fn toy_sheet() {
        let (cell, k) = (96u32, 3.);
        let mut sheet = Pixmap::new(cell * 12, cell * 8).unwrap();
        for kind in 0..8 {
            let mut m = Motion::default();
            run(&mut m, kind, Pt(if kind == 3 { -5. } else { 5. }, 1.5), 30);
            for i in 0..12 {
                let still = i > 8;
                let shift = if still {
                    Pt::default()
                } else {
                    Pt(if kind == 3 { -5. } else { 5. }, 1.5)
                };
                run(&mut m, kind, shift, if still { 20 } else { 2 });
                let mut pix = Pixmap::new(cell, cell).unwrap();
                sticker(&mut pix, k, kind, m.pose(kind, 0.));
                for v in 0..cell {
                    for (x, y) in [(v, 0), (0, v), (v, cell - 1), (cell - 1, v)] {
                        assert!(pix.pixel(x, y).unwrap().alpha() < 20, "{kind} is cut off");
                    }
                }
                sheet.draw_pixmap(
                    (i * cell) as i32,
                    kind as i32 * cell as i32,
                    pix.as_ref(),
                    &Default::default(),
                    Default::default(),
                    None,
                );
            }
        }
        sheet.save_png("target/toys.png").unwrap();
    }
}

/// Draws a toy on a square picture that covers 32 points.
pub fn sticker(pix: &mut tiny_skia::Pixmap, scale: f32, kind: usize, pose: Pose) {
    let k = match kind {
        0 => 0.40,
        6 => 0.46,
        _ => 0.44,
    };
    sticker_toy(&mut Canvas::new(pix, scale).at(16., 16., k), kind, pose);
}
