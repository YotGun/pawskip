//! Flat paint for every surface. Colors are looked up in the figure's rest
//! space, so markings stay attached to the body while it bends and turns.
use crate::{
    dog,
    model::bunny,
    rig::{Frame3, V},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mat {
    Solid(u32),
    Body,
    Head,
    Ear {
        left: bool,
    },
    Leg {
        front: bool,
    },
    Tail,
    /// The muzzle of a dog.
    Snout,
    /// Cotton with vine scrolls, red or blue.
    Cloth {
        blue: bool,
    },
    Dots,
    Knit,
    Night,
    Santa,
    Koban,
    Fleece,
    HoodEar,
    Straw,
    BlueBow,
    Frog,
    FrogEye,
    Party,
    Leaf,
    /// A paper cup in a metal frame.
    Latte,
}
/// Where the eyes are and what they look like.
pub struct Eyes {
    pub at: (f32, f32),
    pub size: (f32, f32),
    pub iris: u32,
    /// How much of the eye is pupil.
    pub pupil: f32,
    pub ring: u32,
    pub ink: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub pet: usize,
    /// 0 is open and 1 is closed.
    pub lid: f32,
    pub mouth: f32,
    /// Eyes squeezed shut in a smile.
    pub happy: f32,
    /// Spirals instead of eyes, turned by `spin`.
    pub dizzy: f32,
    pub spin: f32,
    /// A wiggling nose.
    pub sniff: f32,
    /// Where the head is, for the marks drawn around it.
    pub head: Frame3,
    /// Height of the topmost ear or hat above the feet, on the page.
    pub crown: f32,
}

struct Fur {
    base: u32,
    dark: u32,
    light: u32,
    white: u32,
    ear: u32,
    nose: u32,
    iris: u32,
    /// Around the eyes, and the closed eyelids themselves.
    ring: u32,
    ink: u32,
    lip: u32,
}
const FURS: [Fur; 8] = [
    Fur {
        base: 0x92857a,
        dark: 0x564c47,
        light: 0xb9a793,
        white: 0xeee3d6,
        ear: 0xdca894,
        nose: 0xb87468,
        iris: 0x8f9a5c,
        ring: 0xb9a793,
        ink: 0x4a3a33,
        lip: 0x7a5a50,
    },
    Fur {
        base: 0xe99c50,
        dark: 0xc86f2e,
        light: 0xf6bd7c,
        white: 0xf4e4cf,
        ear: 0xf0ab95,
        nose: 0xd97f72,
        iris: 0xb98a35,
        ring: 0xf6bd7c,
        ink: 0x4a3a33,
        lip: 0x7a5a50,
    },
    Fur {
        base: 0x3f3b43,
        dark: 0x3f3b43,
        light: 0x3f3b43,
        white: 0xeee5da,
        ear: 0xc99089,
        nose: 0xc98079,
        iris: 0xd8b248,
        ring: 0x6b6570,
        ink: 0x8c8490,
        lip: 0x7a5a50,
    },
    Fur {
        base: 0xa57d56,
        dark: 0xa57d56,
        light: 0xa57d56,
        white: 0xf3e2cf,
        ear: 0xe3a39b,
        nose: 0xdc9488,
        iris: 0x17130f,
        ring: 0xe6dacb,
        ink: 0x4a3a33,
        lip: 0x7a5a50,
    },
    // Calico. The light and dark tones are the patches.
    Fur {
        base: 0xf1e6d9,
        dark: 0x4a4142,
        light: 0xe2975a,
        white: 0xf1e6d9,
        ear: 0xe9b0a2,
        nose: 0xd98c80,
        iris: 0xa9a04c,
        ring: 0xfaf2e6,
        ink: 0x4a3a33,
        lip: 0x7a5a50,
    },
    // Siamese, with dark points.
    Fur {
        base: 0xe6d5bf,
        dark: 0x5f4d45,
        light: 0xb39a85,
        white: 0xf0e4d3,
        ear: 0x8a6f66,
        nose: 0x40332f,
        iris: 0x5f9fd0,
        ring: 0x86705f,
        ink: 0xe0cdb8,
        lip: 0x33282a,
    },
    // Smoky blue gray all over.
    Fur {
        base: 0x7d8794,
        dark: 0x6c7683,
        light: 0x929ca8,
        white: 0x98a2ad,
        ear: 0xb9a0a4,
        nose: 0x59606c,
        iris: 0x9cc06a,
        ring: 0x99a3ae,
        ink: 0x3a414c,
        lip: 0x4b525e,
    },
    // Snow bunny.
    Fur {
        base: 0xe2dfe3,
        dark: 0xe2dfe3,
        light: 0xe2dfe3,
        white: 0xfbf8f6,
        ear: 0xf0b9b4,
        nose: 0xe2918e,
        iris: 0x17130f,
        ring: 0xf6f3f2,
        ink: 0x5d5460,
        lip: 0x7a5a50,
    },
];
const CALICO: usize = 4;
const SIAMESE: usize = 5;
const SMOKY: usize = 6;
const PUPIL: u32 = 0x17130f;

/// Quick inline sine and cosine. Accurate to about one part in ten thousand,
/// far finer than a pixel of paint, and much cheaper than the library calls.
pub trait Wave {
    fn wave(self) -> f32;
    fn cowave(self) -> f32;
}
impl Wave for f32 {
    fn wave(self) -> f32 {
        let half = self * std::f32::consts::FRAC_1_PI;
        let n = (half + if half < 0. { -0.5 } else { 0.5 }) as i32;
        let x = self - n as f32 * std::f32::consts::PI;
        let q = x * x;
        let s =
            x * (1. + q * (-0.166_666_6 + q * (0.008_333_2 + q * (-0.000_198_4 + q * 2.75e-6))));
        if n & 1 == 0 {
            s
        } else {
            -s
        }
    }
    fn cowave(self) -> f32 {
        (self + std::f32::consts::FRAC_PI_2).wave()
    }
}

pub fn hyp(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}
fn seg(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((px - a.0) * dx + (py - a.1) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
    hyp(px - a.0 - dx * t, py - a.1 - dy * t)
}
/// A brush stroke that tapers toward its end point.
fn dash(px: f32, py: f32, a: (f32, f32), b: (f32, f32), w: f32) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((px - a.0) * dx + (py - a.1) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
    hyp(px - a.0 - dx * t, py - a.1 - dy * t) < w * (1. - 0.75 * t * t)
}

impl Look {
    pub fn color(&self, mat: Mat, p: V) -> u32 {
        let fur = matches!(
            mat,
            Mat::Head | Mat::Body | Mat::Snout | Mat::Tail | Mat::Ear { .. } | Mat::Leg { .. }
        );
        if let Some(b) = dog::breed(self.pet).filter(|_| fur) {
            return dog::paint(self, b, mat, p);
        }
        let f = &FURS[self.pet % FURS.len()];
        let striped = self.pet < 2;
        match mat {
            Mat::Snout => f.base,
            Mat::Solid(c) => c,
            Mat::Head => self.head(f, p),
            Mat::Body => self.body(f, p, striped),
            Mat::Leg { front } => {
                // Height runs from the shoulder at 1 to the paw at 0.
                let sock = match self.pet {
                    3 | 7 | SMOKY => return f.base,
                    CALICO => {
                        let patch = !front && p.1 > 0.62 + 0.06 * (p.0 * 0.9).wave();
                        return if patch { f.light } else { f.base };
                    }
                    SIAMESE => {
                        let edge = p.1 - 0.03 * (p.0 * 1.3).wave();
                        return match edge {
                            v if v < 0.40 => f.dark,
                            v if v < 0.50 => f.light,
                            _ => f.base,
                        };
                    }
                    _ if front => 0.26,
                    _ => 0.34,
                };
                if p.1 < sock + 0.03 * (p.0 * 1.3).wave() {
                    f.white
                } else if striped && ((p.1 - 0.5) * 21. + p.0 * 0.16).wave() > 0.42 && p.1 < 0.98 {
                    f.dark
                } else {
                    f.base
                }
            }
            Mat::Tail => {
                let s = p.2;
                match self.pet {
                    3 | 7 => return f.white,
                    SIAMESE => return if s < 0.1 { f.light } else { f.dark },
                    SMOKY => return if s > 0.8 { f.dark } else { f.base },
                    CALICO => {
                        let s = s + 0.02 * (p.0 * 0.8).wave();
                        return match s {
                            v if v < 0.38 => f.light,
                            v if v < 0.72 => f.dark,
                            _ => f.base,
                        };
                    }
                    _ => {}
                }
                if s > 0.84 {
                    f.dark
                } else if striped {
                    let ring = (s * 27. + p.0 * 0.05).wave();
                    if ring > 0.25 {
                        f.dark
                    } else if ring < -0.55 {
                        f.light
                    } else {
                        f.base
                    }
                } else {
                    f.base
                }
            }
            Mat::Ear { left } => {
                let w = if bunny(self.pet) { 0.60 } else { 0.62 };
                if p.2 > 0.05 && p.0.abs() < w && p.1 < 0.86 && p.1 > 0.02 {
                    f.ear
                } else if self.pet == SIAMESE || (self.pet == CALICO && left) {
                    f.dark
                } else if self.pet == CALICO {
                    f.light
                } else if striped && (p.1 > 0.8 || p.2 < -0.2) {
                    if p.1 > 0.55 {
                        f.dark
                    } else {
                        f.base
                    }
                } else {
                    f.base
                }
            }
            Mat::Cloth { blue } => cloth(p.0, p.1, blue),
            Mat::Dots => {
                let row = (p.1 / 4.2).floor();
                let shift = if row as i32 % 2 == 0 { 0. } else { 2.1 };
                let u = p.0 + shift;
                let (x, y) = (u - ((u / 4.2).floor() + 0.5) * 4.2, p.1 - (row + 0.5) * 4.2);
                if hyp(x, y) < 0.95 {
                    0xfff3d8
                } else {
                    0xe0a43c
                }
            }
            Mat::Knit => {
                // Ribs that run up to the bobble.
                if (p.0.atan2(p.2) * 13.).wave() > 0.45 {
                    0x4f8f95
                } else {
                    0x62a5a9
                }
            }
            Mat::Night => {
                // Small golden stars on a violet sky.
                let row = (p.1 / 7.).floor();
                let a = p.0.atan2(p.2) * 1.1 + row * 0.9;
                let (u, v) = ((a - a.floor() - 0.5) * 9., p.1 - (row + 0.5) * 7.);
                if u.abs() + v.abs() + (u * v).abs() * 1.6 < 1.7 {
                    0xf5cf62
                } else {
                    0x6c5b9b
                }
            }
            Mat::Santa => {
                if (p.1 * 0.8 + (p.0 * 0.5).wave()).wave() > 0.9 {
                    0xba3339
                } else {
                    0xd2434a
                }
            }
            Mat::Koban => {
                let p = p * 1.24;
                let e = hyp(p.0 / 2.5, p.1 / 3.9);
                if e > 0.86 || (p.0.abs() < 1.1 && (p.1 * 3.4).wave() > 0.25 && p.1.abs() < 2.6) {
                    0xb9832a
                } else {
                    0xf5ce66
                }
            }
            Mat::Fleece => {
                let n = (p.0 * 1.35 + (p.1 * 0.9).wave()).wave()
                    * (p.1 * 1.4 + (p.2 * 1.1).cowave()).wave();
                if n > 0.55 {
                    0xb0837a
                } else {
                    0xa27468
                }
            }
            Mat::HoodEar => {
                if p.2 > 0.05 && p.0.abs() < 0.66 && p.1 < 0.9 && p.1 > 0.03 {
                    if p.0.abs() < 0.13 && p.1 < 0.62 {
                        0xcf9f82
                    } else {
                        0xe6bd9d
                    }
                } else {
                    0xa27468
                }
            }
            Mat::Straw => {
                // Offset rows of crochet pips on red yarn.
                let row = (p.1 / 4.6).floor();
                let a = p.0.atan2(p.2) * 14. / 5.2 + if row as i32 % 2 == 0 { 0.5 } else { 0. };
                let (u, v) = ((a - a.floor() - 0.5) * 5.2, p.1 - (row + 0.5) * 4.6);
                if p.1 < 20.5 && hyp(u / 0.75, v / 1.15) < 1. {
                    0xffecc8
                } else {
                    0xe04448
                }
            }
            Mat::BlueBow => {
                if seg(p.0.abs(), p.1, (3.4, 0.6), (11., 2.2)) < 0.75
                    || seg(p.0.abs(), p.1, (3.4, -0.8), (9., -2.6)) < 0.6
                {
                    0x8db1df
                } else {
                    0xb9d3f3
                }
            }
            Mat::Frog => {
                let (x, y) = (p.0.abs(), p.1);
                if p.2 > 4. {
                    if hyp((x - 10.5) / 2.4, (y - 11.5) / 1.5) < 1. {
                        return 0xf3a79c;
                    }
                    if x < 4.6 && (y - 11.3 - x * x * 0.075).abs() < 0.62 {
                        return 0x3b5b38;
                    }
                }
                0x93c77c
            }
            Mat::FrogEye => {
                if p.2 > 2.4 {
                    let r = hyp(p.0, p.1);
                    if hyp(p.0 + 0.9, p.1 - 1.) < 0.75 {
                        return 0xffffff;
                    }
                    if r < 2.2 {
                        return PUPIL;
                    }
                    if r < 3.9 {
                        return 0xfffbf0;
                    }
                }
                0x93c77c
            }
            Mat::Party => {
                let a = p.0.atan2(p.2) * 1.2 + p.1 * 0.42;
                if a.wave() > 0. {
                    0xf6c65a
                } else {
                    0xe98a92
                }
            }
            Mat::Latte => {
                // From the bottom at 0 to the lid at 1, and across from -1 to 1.
                let V(x, y, _) = p;
                const CHROME: u32 = 0xb4bbc2;
                const ENAMEL: u32 = 0xfdfbf6;
                if x.abs() > 0.84 || !(0.04..0.96).contains(&y) {
                    return CHROME;
                }
                // The green badge on the sleeve, with a paw print.
                let (u, v) = (x.abs() * 3.5, (y - 0.465) * 14.);
                let r = hyp(u, v);
                if r < 2.5 {
                    let pad = hyp(u / 1.05, (v + 0.62) / 0.78) < 1.;
                    let toe = hyp(u - 0.5, v - 0.98) < 0.44 || hyp(u - 1.32, v - 0.3) < 0.42;
                    return if r > 2.15 || pad || toe {
                        ENAMEL
                    } else {
                        0x2f9e48
                    };
                }
                match y {
                    y if y > 0.70 && (y - 0.82).abs() < 0.018 => CHROME,
                    y if (0.22..0.69).contains(&y) => 0xb98650,
                    y if (y - 0.695).abs() < 0.016 || (y - 0.21).abs() < 0.016 => CHROME,
                    _ => ENAMEL,
                }
            }
            Mat::Leaf => {
                if p.0.abs() < 0.55 {
                    0x5f9a48
                } else {
                    0x8cc15e
                }
            }
        }
    }

    fn body(&self, f: &Fur, p: V, striped: bool) -> u32 {
        let V(x, y, z) = p;
        let side = x.abs();
        let wave = (z * 0.45).wave() * 0.9 + (side * 0.6).cowave() * 0.7;
        if bunny(self.pet) {
            // Only the belly is pale, and it shows once the bunny sits up.
            return if y < -5.5 && side < 9.4 - (z - 2.).abs() * 0.2 && z > -17. {
                f.white
            } else {
                f.base
            };
        }
        match self.pet {
            SMOKY => return f.base,
            SIAMESE => {
                // A little darker along the back.
                let back = y > 12. + wave * 0.5 && side < 6.5;
                return if back { 0xd5bfa5 } else { f.base };
            }
            CALICO => {
                // Big soft patches, different on both sides.
                let blot = |cx: f32, cy: f32, cz: f32, r: f32| {
                    let d = V((x - cx) * 0.8, y - cy, z - cz).len();
                    d < r + 1.1 * (z * 0.7 + y * 0.5).wave()
                };
                return if blot(9., 9., -11., 10.) || blot(-10., 6., 6., 7.5) {
                    f.light
                } else if blot(-8., 11., -12., 9.) || blot(10., 10., 7.5, 6.5) {
                    f.dark
                } else {
                    f.base
                };
            }
            _ => {}
        }
        // White runs from the chin through the ruff to the belly.
        let bib = z > 9.5 + (y + 5.) * 0.55 + wave && side < 11.5 && y < 10.;
        let belly = y < -7.4 + wave && side < 10.;
        if bib || belly {
            return f.white;
        }
        if !striped {
            return f.base;
        }
        // Dark saddle along the back.
        if y > 11. + wave * 0.6 && side < 5.6 {
            return f.dark;
        }
        // Broken flank bars that lean back as they fall.
        let u = z * 0.62 + y * 0.16 + (y * 0.33 + z * 0.12).wave() * 0.75;
        let bar = u.wave();
        if bar > 0.42 && y > -5. - 2.5 * (z * 0.9).wave() {
            f.dark
        } else if bar < -0.72 && y < 8. {
            f.light
        } else {
            f.base
        }
    }

    fn head(&self, f: &Fur, p: V) -> u32 {
        let V(x, y, z) = p;
        let side = x.abs();
        let bunny = bunny(self.pet);
        if z > 1. {
            if let Some(c) = self.face(f, side, x, y) {
                return c;
            }
        }
        if bunny {
            let cheek = hyp((side - 7.4) / 9.6, (y + 7.6) / 5.4) < 1.
                || (side < 8. && y < -4.6 && y > -14.);
            return if z > 3. && cheek { f.white } else { f.base };
        }
        match self.pet {
            SMOKY => {
                let muzzle = z > 4. && hyp(x / 7.6, (y + 7.4) / 4.6) < 1.;
                return if muzzle { f.white } else { f.base };
            }
            SIAMESE => {
                let d = hyp(x / 12.4, (y + 1.6) / 10.4) + 0.05 * (side * 0.9).wave();
                return match d {
                    d if z > 0. && d < 0.88 => f.dark,
                    d if z > 0. && d < 1.08 => f.light,
                    _ => f.base,
                };
            }
            CALICO => {
                let low = y < -5. + 0.8 * (x * 0.6).wave();
                let mid = side < 2.4 + 0.5 * (y * 0.7).wave() && z > 0.;
                return if low || mid {
                    f.base
                } else if x > 0. {
                    f.light
                } else {
                    f.dark
                };
            }
            _ => {}
        }
        // White muzzle and chin, widening over the lower cheeks.
        let mask = if self.pet == 2 {
            side < 1.5 + (6. - y).max(0.) * 0.62 && y < 8.
        } else {
            y < -5.8 + side * -0.17 + (side * 0.9).wave() * 0.5 || (side < 5.4 && y < -3.2)
        };
        if z > 2. && mask || z > -4. && y < -10.5 {
            return f.white;
        }
        if self.pet == 2 {
            return f.base;
        }
        if z > 2. {
            // Tan bridge, pale brows and the forehead M.
            let brow = dash(side, y, (4.4, 4.6), (9.6, 7.4), 1.5);
            if side < 2. && y < 4. {
                return f.light;
            }
            let m = dash(side, y, (4.6, 7.8), (6.4, 17.), 1.5)
                || dash(side, y, (4.6, 7.8), (2.3, 11.), 1.2)
                || dash(side, y, (0., 9.), (0., 18.), 1.35)
                || dash(side, y, (10.6, 9.), (11.5, 14.), 1.3);
            if m {
                return f.dark;
            }
            if brow {
                return f.light;
            }
        }
        // Cheek stripes start behind the eyes and wrap around.
        if side > 11.5 {
            let cy = y - 0.8 + (z - 8.).max(-12.) * -0.10;
            if (cy.abs() < 1.15 && z > -7.) || ((cy + 4.9).abs() < 1.05 && z > -5.) {
                return f.dark;
            }
        }
        // Crown stripes run back between the ears.
        if z <= 2. && y > 1. && (side < 1.6 || (side - 6.).abs() < 1.5) {
            return f.dark;
        }
        f.base
    }

    /// The eyes in every mood, for anyone who has two of them.
    pub fn eyes(&self, e: &Eyes, side: f32, x: f32, y: f32) -> Option<u32> {
        let ((ex, ey), (rx, ry)) = (e.at, e.size);
        let (dx, dy) = (side - ex, y - ey);
        let pale = FURS[self.pet % FURS.len()].light;
        if self.dizzy > 0.02 {
            let (sx, r) = (x.signum(), hyp(dx, dy));
            if r < 6.1 {
                let turn = r / 2.5 - (dy.atan2(dx * sx) + self.spin) / std::f32::consts::TAU;
                let arm = turn - turn.floor();
                return Some(if r > 5.3 || arm < 0.42 {
                    PUPIL
                } else {
                    0xfff8ea
                });
            }
        } else if self.happy > 0.5 {
            // Two little arches.
            if dx.abs() < 3.9 && (dy - 0.9 + dx * dx * 0.17).abs() < 0.82 {
                return Some(e.ink);
            }
            if self.pet < 2 && hyp(dx / 5.2, dy / 3.2) < 1. {
                return Some(pale);
            }
        } else if self.lid > 0.55 {
            // Resting lashes, a flat curve that dips in the middle.
            if dx.abs() < 3.6 && (dy + 1.7 - dx * dx * 0.13).abs() < 0.72 {
                return Some(e.ink);
            }
            if self.pet < 2 && hyp(dx / 5., (dy + 1.) / 2.6) < 1. {
                return Some(pale);
            }
        } else {
            let open = 1. - self.lid * 1.4;
            let r = hyp(dx / rx, dy / (ry * open));
            if r < 1. {
                // Highlights sit on the same side of both eyes.
                let gx = x - x.signum() * ex;
                if hyp(gx + 1.0, dy - 1.5) < 1.0 {
                    return Some(0xffffff);
                }
                let tall = e.pupil * 1.16;
                let pupil = hyp(dx / (rx * e.pupil), (dy - 0.1) / (ry * open * tall));
                return Some(if pupil < 1. || r > 0.93 {
                    PUPIL
                } else {
                    e.iris
                });
            }
            if hyp(dx / (rx + 1.35), dy / (ry * open + 1.35)) < 1. {
                return Some(e.ring);
            }
        }
        None
    }

    fn face(&self, f: &Fur, side: f32, x: f32, y: f32) -> Option<u32> {
        let bunny = bunny(self.pet);
        let eyes = Eyes {
            at: if bunny { (10., 1.2) } else { (8.8, 0.8) },
            size: if bunny { (2.9, 3.5) } else { (3.7, 4.2) },
            iris: f.iris,
            // A bunny's eyes are all pupil.
            pupil: if bunny { 9. } else { 0.74 },
            ring: f.ring,
            // Closed eyes have to stand out from every patch.
            ink: match self.pet {
                CALICO if x < 0. => 0xa8989a,
                _ => f.ink,
            },
        };
        if let Some(c) = self.eyes(&eyes, side, x, y) {
            return Some(c);
        }
        let ny = if bunny { -2.4 + self.sniff } else { -4.4 };
        let d = y - ny;
        if self.mouth > 0.05 {
            let r = hyp(x / 2.5, (d + 4.4) / (3. * self.mouth));
            if r < 1. {
                return Some(if d < -4.6 { 0xe58a86 } else { 0x7a3a3a });
            }
        }
        // Rounded triangular nose with a soft two curve mouth.
        let half = if bunny { 1.25 } else { 1.9 };
        if d < 1. && d > -1.5 && side < half * (1. - (0.7 - d).max(0.) * 0.36) {
            return Some(f.nose);
        }
        if !bunny {
            let lip = d + 3.4;
            let stem = side < 0.42 && d < -1. && d > -3.3;
            let curl = side < 3.7 && (lip + (side * 0.86).wave() * 1.05).abs() < 0.5;
            if stem || curl {
                return Some(f.lip);
            }
        }
        None
    }
}

/// Karakusa print, cream vine scrolls on cotton. `u` runs across the fabric
/// and `v` along it.
fn cloth(u: f32, v: f32, blue: bool) -> u32 {
    let ground = if blue { 0x3d68a8 } else { 0xc93a31 };
    const VINE: u32 = 0xf1cfae;
    let (cw, ch) = (5.6, 5.2);
    let row = (v / ch).floor();
    let shift = if row as i32 % 2 == 0 { 0. } else { cw * 0.5 };
    let col = ((u + shift) / cw).floor();
    let x = u + shift - (col + 0.5) * cw;
    let y = v - (row + 0.5) * ch;
    let flip = if (row + col) as i32 % 2 == 0 { 1. } else { -1. };
    let r = hyp(x, y);
    let a = (y * flip).atan2(x);
    // One tight curl with a scalloped outer turn, like the woven original.
    let turn = r / 1.55 - a / std::f32::consts::TAU;
    let arm = (turn - turn.floor() - 0.5).abs() * 1.55;
    if r < 2.35 + 0.22 * (a * 5.).wave() && arm < 0.36 {
        return VINE;
    }
    let wander = (y - 1.9 * (x * 0.62).wave() + 2.3).abs();
    if r > 2.2 && wander < 0.3 {
        return VINE;
    }
    ground
}

#[cfg(test)]
mod tests {
    use super::Wave;
    #[test]
    fn quick_sine_is_accurate() {
        for i in -40000..40000 {
            let x = i as f32 * 0.005;
            assert!(
                (x.wave() - x.sin()).abs() < 1e-4 && (x.cowave() - x.cos()).abs() < 1e-4,
                "{x}"
            );
        }
    }
}
