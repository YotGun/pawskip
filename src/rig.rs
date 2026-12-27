//! A tiny software renderer for sticker style 3D figures.
//! Figures are built from ellipsoids, drawn flat with a depth buffer, then
//! wrapped in a rounded cream outline and given a soft shadow on the ground.
use crate::coat::{Look, Mat};
use std::{
    cell::RefCell,
    ops::{Add, Mul, Sub},
};
use tiny_skia::Pixmap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V(pub f32, pub f32, pub f32);
impl V {
    pub fn dot(self, b: V) -> f32 {
        self.0 * b.0 + self.1 * b.1 + self.2 * b.2
    }
    pub fn cross(self, b: V) -> V {
        V(
            self.1 * b.2 - self.2 * b.1,
            self.2 * b.0 - self.0 * b.2,
            self.0 * b.1 - self.1 * b.0,
        )
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn unit(self) -> V {
        self * (1. / self.len().max(1e-5))
    }
    pub fn mix(self, b: V, t: f32) -> V {
        self + (b - self) * t
    }
}
impl Add for V {
    type Output = V;
    fn add(self, b: V) -> V {
        V(self.0 + b.0, self.1 + b.1, self.2 + b.2)
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, b: V) -> V {
        V(self.0 - b.0, self.1 - b.1, self.2 - b.2)
    }
}
impl Mul<f32> for V {
    type Output = V;
    fn mul(self, s: f32) -> V {
        V(self.0 * s, self.1 * s, self.2 * s)
    }
}

/// Orthonormal axes, right, up and forward.
#[derive(Clone, Copy, Debug)]
pub struct Rot(pub V, pub V, pub V);
impl Rot {
    pub const ID: Rot = Rot(V(1., 0., 0.), V(0., 1., 0.), V(0., 0., 1.));
    pub fn of(self, v: V) -> V {
        self.0 * v.0 + self.1 * v.1 + self.2 * v.2
    }
    pub fn inv(self, v: V) -> V {
        V(self.0.dot(v), self.1.dot(v), self.2.dot(v))
    }
    pub fn then(self, b: Rot) -> Rot {
        Rot(self.of(b.0), self.of(b.1), self.of(b.2))
    }
    /// Positive pitch tips the forward axis down.
    pub fn x(a: f32) -> Rot {
        let (s, c) = a.sin_cos();
        Rot(V(1., 0., 0.), V(0., c, s), V(0., -s, c))
    }
    /// Positive yaw turns the forward axis to the right.
    pub fn y(a: f32) -> Rot {
        let (s, c) = a.sin_cos();
        Rot(V(c, 0., -s), V(0., 1., 0.), V(s, 0., c))
    }
    /// Positive roll leans the up axis to the left.
    pub fn z(a: f32) -> Rot {
        let (s, c) = a.sin_cos();
        Rot(V(c, s, 0.), V(-s, c, 0.), V(0., 0., 1.))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Frame3 {
    pub o: V,
    pub m: Rot,
}
impl Frame3 {
    pub fn at(self, v: V) -> V {
        self.o + self.m.of(v)
    }
    pub fn sub(self, v: V, m: Rot) -> Frame3 {
        Frame3 {
            o: self.at(v),
            m: self.m.then(m),
        }
    }
    pub fn local(self, p: V) -> V {
        self.m.inv(p - self.o)
    }
}

pub type Keep = fn(V) -> bool;
#[derive(Clone, Copy)]
pub struct Blob {
    pub c: V,
    pub m: Rot,
    pub r: V,
    /// Center in the coordinate space the coat is painted in.
    pub rest: V,
    /// Converts model units into paint units along each local axis.
    pub scale: V,
    pub mat: Mat,
    /// Overlaps between different groups get a contour line.
    pub group: u8,
    pub keep: Option<Keep>,
}

#[derive(Default)]
pub struct Scene {
    pub blobs: Vec<Blob>,
}
impl Scene {
    pub fn blob(&mut self, f: Frame3, at: V, r: V, mat: Mat, group: u8) -> &mut Blob {
        self.blobs.push(Blob {
            c: f.at(at),
            m: f.m,
            r,
            rest: at,
            scale: V(1., 1., 1.),
            mat,
            group,
            keep: None,
        });
        self.blobs.last_mut().unwrap()
    }
    pub fn ball(&mut self, f: Frame3, at: V, r: f32, mat: Mat, group: u8) {
        self.blob(f, at, V(r, r, r), mat, group);
    }
    /// A tapered tube. The radius is interpolated between both ends.
    pub fn rod(&mut self, f: Frame3, a: V, b: V, ra: f32, rb: f32, mat: Mat, group: u8) {
        let n = ((b - a).len() / (ra.min(rb) * 0.42)).ceil().clamp(1., 24.) as i32;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            self.ball(f, a.mix(b, t), ra + (rb - ra) * t, mat, group);
        }
    }
}

/// Camera height above the ground, measured from the reel.
pub const TILT: f32 = 0.50;
pub const OUTLINE: f32 = 3.5;
const RIM: [f32; 3] = [250., 242., 230.];
const SS: usize = 2;
const NOTCH: f32 = 1.7;
/// Samples filled at a time.
const STRIP: usize = 8;

/// One row of samples across an ellipsoid.
struct Row {
    id: u32,
    begin: f32,
    per: f32,
    mid: f32,
    fall: f32,
    room: f32,
    lean: f32,
    base: f32,
    deep: f32,
    peak: f32,
}
impl Row {
    /// Keeps whatever is nearest. `keep` can cut holes.
    #[inline(always)]
    fn fill(&self, zs: &mut [f32], ids: &mut [u32], keep: Option<impl Fn(f32, f32) -> bool>) {
        const AT: [f32; STRIP] = [0., 1., 2., 3., 4., 5., 6., 7.];
        let Row {
            id,
            begin,
            per,
            mid,
            fall,
            room,
            lean,
            base,
            deep,
            peak,
        } = *self;
        let zs = zs.as_chunks_mut::<STRIP>().0;
        let ids = ids.as_chunks_mut::<STRIP>().0;
        for (n, (zs, ids)) in zs.iter_mut().zip(ids).enumerate() {
            if zs.iter().fold(true, |hidden, z| hidden & (*z >= peak)) {
                continue;
            }
            let start = begin + (n * STRIP) as f32 * per;
            // Separate branch free steps, each a few vector instructions.
            let x: [f32; STRIP] = std::array::from_fn(|i| start + AT[i] * per);
            let square: [f32; STRIP] = std::array::from_fn(|i| {
                let off = x[i] - mid;
                fall * (room - off * off)
            });
            let root: [f32; STRIP] = std::array::from_fn(|i| square[i].abs().sqrt());
            let v: [f32; STRIP] = std::array::from_fn(|i| base + (root[i] - lean * x[i]) * deep);
            let mut front: [u32; STRIP] = std::array::from_fn(|i| {
                (((v[i] > zs[i]) & (square[i] >= 0.)) as u32).wrapping_neg()
            });
            if let Some(keep) = &keep {
                for i in 0..STRIP {
                    if front[i] != 0 && !keep(x[i], v[i]) {
                        front[i] = 0;
                    }
                }
            }
            for i in 0..STRIP {
                zs[i] = f32::from_bits(v[i].to_bits() & front[i] | zs[i].to_bits() & !front[i]);
                ids[i] = id & front[i] | ids[i] & !front[i];
            }
        }
    }
}

/// Marks samples outside the figure, and those covered by its outline.
const EMPTY: u32 = u32::MAX;
const EDGE: u32 = u32::MAX - 1;

#[derive(Default)]
struct Buffers {
    z: Vec<f32>,
    id: Vec<u32>,
    flat: Vec<u32>,
    step: Vec<u8>,
    near: Vec<u16>,
    far: Vec<u16>,
    soft: Vec<f32>,
    soft2: Vec<f32>,
}

/// Replaces zero cells and everything around them with their squared distance
/// to the nearest zero. Values are exact up to `reach` cells and larger beyond.
/// Plain passes over short rows let the compiler use vector instructions.
fn distance(d: &mut [u16], tmp: &mut Vec<u16>, w: usize, h: usize, reach: usize) {
    let reach = reach.min(253);
    let cap = reach as u16 + 1;
    for v in d.iter_mut() {
        *v = (*v).min(cap);
    }
    for y in 1..h {
        let (done, rest) = d.split_at_mut(y * w);
        for (v, up) in rest[..w].iter_mut().zip(&done[(y - 1) * w..]) {
            *v = (*v).min(up + 1);
        }
    }
    for y in (1..h).rev() {
        let (rest, done) = d.split_at_mut(y * w);
        for (v, down) in rest[(y - 1) * w..].iter_mut().zip(&done[..w]) {
            *v = (*v).min(down + 1);
        }
    }
    for row in d.chunks_exact_mut(w) {
        if row.iter().fold(cap, |a, v| a.min(*v)) == cap {
            row.fill(cap * cap);
            continue;
        }
        for v in row.iter_mut() {
            *v *= *v;
        }
        tmp.clear();
        tmp.extend_from_slice(row);
        for dx in 1..=reach.min(w - 1) {
            let add = (dx * dx) as u16;
            for (v, near) in row[dx..].iter_mut().zip(&tmp[..w - dx]) {
                *v = (*v).min(near.saturating_add(add));
            }
            for (v, near) in row[..w - dx].iter_mut().zip(&tmp[dx..]) {
                *v = (*v).min(near.saturating_add(add));
            }
        }
    }
}

fn blur(a: &mut [f32], b: &mut [f32], w: usize, h: usize, r: usize) {
    let run = |src: &[f32], dst: &mut [f32], start: usize, step: usize, n: usize| {
        let k = 1. / (2 * r + 1) as f32;
        let mut sum = 0.;
        for i in 0..r.min(n) {
            sum += src[start + i * step];
        }
        for i in 0..n {
            if i + r < n {
                sum += src[start + (i + r) * step];
            }
            if i > r {
                sum -= src[start + (i - r - 1) * step];
            }
            dst[start + i * step] = sum * k;
        }
    };
    for _ in 0..2 {
        for y in 0..h {
            run(a, b, y * w, 1, w);
        }
        for x in 0..w {
            run(b, a, x, w, h);
        }
    }
}

fn over(px: &mut [u8], c: [f32; 3], a: f32) {
    let inv = 1. - a;
    for (d, s) in px.iter_mut().zip([c[0], c[1], c[2], 255.]) {
        *d = (s * a + *d as f32 * inv + 0.5).min(255.) as u8;
    }
}

/// Draw a scene. `foot` is the pixel under the figure's origin on the ground
/// and `k` is the number of pixels per model unit.
pub fn render(scene: &Scene, look: &Look, out: &mut Pixmap, foot: (f32, f32), k: f32, rim: f32) {
    paint(scene, look, out, foot, k, rim, true)
}
/// The same drawing without a shadow, for portraits.
pub fn render_flat(
    scene: &Scene,
    look: &Look,
    out: &mut Pixmap,
    foot: (f32, f32),
    k: f32,
    rim: f32,
) {
    paint(scene, look, out, foot, k, rim, false)
}
fn paint(
    scene: &Scene,
    look: &Look,
    out: &mut Pixmap,
    foot: (f32, f32),
    k: f32,
    rim: f32,
    ground: bool,
) {
    thread_local! {static BUF: RefCell<Buffers> = RefCell::default();}
    BUF.with_borrow_mut(|b| {
        if ground {
            shadow(b, scene, out, foot, k);
        }
        draw(b, scene, look, out, foot, k, rim)
    });
}

fn draw(
    buf: &mut Buffers,
    scene: &Scene,
    look: &Look,
    out: &mut Pixmap,
    foot: (f32, f32),
    k: f32,
    rim: f32,
) {
    let (st, ct) = TILT.sin_cos();
    let cam = |v: V| V(v.0, v.1 * ct - v.2 * st, v.1 * st + v.2 * ct);
    let (ow, oh) = (out.width() as i32, out.height() as i32);

    // Only the part of the canvas around the figure is processed.
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    let blobs: Vec<_> = scene
        .blobs
        .iter()
        .map(|b| {
            let m = Rot(cam(b.m.0), cam(b.m.1), cam(b.m.2));
            let c = cam(b.c);
            let ext = |x: f32, y: f32, z: f32| {
                ((x * b.r.0).powi(2) + (y * b.r.1).powi(2) + (z * b.r.2).powi(2)).sqrt()
            };
            let (ex, ey) = (ext(m.0 .0, m.1 .0, m.2 .0), ext(m.0 .1, m.1 .1, m.2 .1));
            x0 = x0.min(c.0 - ex);
            x1 = x1.max(c.0 + ex);
            y0 = y0.min(c.1 - ey);
            y1 = y1.max(c.1 + ey);
            (c, m, ex, ey, c.2 + ext(m.0 .2, m.1 .2, m.2 .2))
        })
        .collect();
    let pad = (rim + NOTCH) * k + 4.;
    let left = ((foot.0 + x0 * k - pad).floor() as i32).clamp(0, ow);
    let right = ((foot.0 + x1 * k + pad).ceil() as i32).clamp(left, ow);
    let top = ((foot.1 - y1 * k - pad).floor() as i32).clamp(0, oh);
    let bottom = ((foot.1 - y0 * k + pad).ceil() as i32).clamp(top, oh);
    let (w, h) = ((right - left) as usize * SS, (bottom - top) as usize * SS);
    if w < STRIP || h < 4 {
        return;
    }
    let s = k * SS as f32;
    let (cx, cy) = (
        (foot.0 - left as f32) * SS as f32 - 0.5,
        (foot.1 - top as f32) * SS as f32 - 0.5,
    );
    let n = w * h;
    buf.z.clear();
    buf.z.resize(n, -1e9);
    buf.id.clear();
    buf.id.resize(n, EMPTY);

    // Nearest parts first, so hidden ones change as little memory as possible.
    let mut order: Vec<_> = (0..blobs.len()).collect();
    order.sort_by(|&a, &b| blobs[b].4.total_cmp(&blobs[a].4));
    for i in order {
        let (b, (c, m, ex, ey, _)) = (&scene.blobs[i], blobs[i]);
        let inv = [1. / b.r.0, 1. / b.r.1, 1. / b.r.2];
        let ax = [m.0, m.1, m.2];
        let qx = [ax[0].0 * inv[0], ax[1].0 * inv[1], ax[2].0 * inv[2]];
        let qy = [ax[0].1 * inv[0], ax[1].1 * inv[1], ax[2].1 * inv[2]];
        let qz = [ax[0].2 * inv[0], ax[1].2 * inv[1], ax[2].2 * inv[2]];
        let dot = |p: &[f32; 3], q: &[f32; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
        let (xx, xy, yy) = (dot(&qx, &qx), dot(&qx, &qy), dot(&qy, &qy));
        let (xz, yz, zz) = (dot(&qx, &qz), dot(&qy, &qz), dot(&qz, &qz));
        let ya = ((cy - (c.1 + ey) * s).ceil().max(0.)) as usize;
        let yb = ((cy - (c.1 - ey) * s).floor().min(h as f32 - 1.)) as i32;
        let (fall, per, deep) = (xx * zz - xz * xz, 1. / s, 1. / zz);
        let slope = (fall + xz * xz).sqrt();
        for y in ya as i32..=yb {
            let dy = (cy - y as f32) / s - c.1;
            // Solve for the covered part of the row instead of testing it all.
            let mid = dy * (xz * yz - zz * xy) / fall;
            let room = mid * mid + ((yz * yz - zz * yy) * dy * dy + zz) / fall;
            let half = if room > 0. { room.sqrt() } else { continue }.min(ex * 2.);
            let xa = (cx + (c.0 + mid - half) * s).ceil().max(0.) as usize;
            let xb = (cx + (c.0 + mid + half) * s).floor().min(w as f32 - 1.) as i32;
            if (xb as i64) < xa as i64 {
                continue;
            }
            // Whole strips keep the loop simple. Samples past the rim are
            // rejected while filling, so a strip may reach outside.
            let strips = (xb as usize - xa) / STRIP + 1;
            let xa = xa.min(w.saturating_sub(strips * STRIP));
            let from = y as usize * w + xa;
            let span = from..(from + strips * STRIP).min((y as usize + 1) * w);
            let cut = Row {
                id: i as u32,
                begin: (xa as f32 - cx) * per - c.0,
                per,
                mid,
                fall,
                room,
                lean: xz,
                base: c.2 - yz * dy * deep,
                deep,
                // The nearest this row can get. Strips already covered by
                // something closer are skipped without finding their depth.
                peak: c.2 + (half * slope - xz * mid - yz * dy) * deep + 1e-3,
            };
            let (zs, ids) = (&mut buf.z[span.clone()], &mut buf.id[span]);
            match b.keep {
                None => cut.fill(zs, ids, None::<fn(f32, f32) -> bool>),
                Some(keep) => {
                    let keep = |dx, z| {
                        let d = V(dx, dy, z - c.2);
                        keep(b.rest + V(m.0.dot(d), m.1.dot(d), m.2.dot(d)))
                    };
                    cut.fill(zs, ids, Some(keep))
                }
            }
        }
    }

    if rim > 0. {
        // Close small notches so the outline flows around joints in one stroke.
        let notch = NOTCH * s;
        let reach = rim * s + notch;
        buf.near.clear();
        buf.near.extend(
            buf.id
                .iter()
                .map(|&i| if i == EMPTY { u16::MAX } else { 0 }),
        );
        distance(&mut buf.near, &mut buf.far, w, h, reach.ceil() as usize);
        let limit = (reach * reach) as u16;
        for v in buf.near.iter_mut() {
            *v = if *v > limit { 0 } else { u16::MAX };
        }
        distance(&mut buf.near, &mut buf.far, w, h, notch.ceil() as usize);
        let limit = (notch * notch).ceil() as u16;
        for (id, v) in buf.id.iter_mut().zip(&buf.near) {
            *id = if *id == EMPTY && *v >= limit {
                EDGE
            } else {
                *id
            };
        }
    }

    let unit = 1. / s;
    let line = ((0.95 * s).round() as usize).clamp(1, w.min(h) - 1);
    let paint = |buf: &Buffers, x: usize, y: usize| {
        let at = y * w + x;
        let id = buf.id[at] as usize;
        let b = &scene.blobs[id];
        if let Mat::Solid(c) = b.mat {
            return c;
        }
        let (c, m, ..) = blobs[id];
        let d = V(
            (x as f32 - cx) * unit - c.0,
            (cy - y as f32) * unit - c.1,
            buf.z[at] - c.2,
        );
        look.color(
            b.mat,
            b.rest
                + V(
                    m.0.dot(d) * b.scale.0,
                    m.1.dot(d) * b.scale.1,
                    m.2.dot(d) * b.scale.2,
                ),
        )
    };
    // A contour is drawn where another part passes in front.
    let edge = |buf: &Buffers, x: usize, y: usize| {
        let at = y * w + x;
        let (group, z) = (scene.blobs[buf.id[at] as usize].group, buf.z[at]);
        let test = |j: usize| {
            let gap = buf.z[j] - z;
            // Empty samples lie far behind, so they never get past this.
            gap > 3.2 && (gap > 7.5 || scene.blobs[buf.id[j] as usize].group != group)
        };
        x >= line && test(at - line)
            || x + line < w && test(at + line)
            || y >= line && test(at - line * w)
            || y + line < h && test(at + line * w)
    };
    // One color per pixel first. Only pixels where the paint changes, or where
    // parts meet, are then sampled in full.
    let (pw, ph) = (w / SS, h / SS);
    // Find samples with something well in front of them, a whole row at a time.
    buf.step.clear();
    buf.step.resize(n, 0);
    for y in 0..h {
        let row = y * w;
        let z = &buf.z[row..row + w];
        let out = &mut buf.step[row..row + w];
        let mut mark = |from: usize, to: usize, near: &[f32]| {
            for (s, (z, near)) in out[from..to].iter_mut().zip(z[from..to].iter().zip(near)) {
                *s |= (near - z > 3.2) as u8;
            }
        };
        mark(line, w, z);
        mark(0, w - line, &z[line..]);
        if y >= line {
            mark(0, w, &buf.z[row - line * w..]);
        }
        if y + line < h {
            mark(0, w, &buf.z[row + line * w..]);
        }
    }
    buf.flat.clear();
    buf.flat.resize((pw + 1) * (ph + 1), EMPTY);
    for y in 0..ph {
        for x in 0..pw {
            if buf.id[(y * w + x) * SS] < EDGE {
                buf.flat[y * (pw + 1) + x] = paint(buf, x * SS, y * SS);
            }
        }
    }
    let data = out.data_mut();
    for oy in 0..ph {
        let (top_ids, low_ids) = buf.id[oy * SS * w..(oy + 1) * SS * w].split_at(w);
        for (ox, (a, b)) in top_ids
            .chunks_exact(SS)
            .zip(low_ids.chunks_exact(SS))
            .enumerate()
        {
            let ids = [a[0], a[1], b[0], b[1]];
            if ids == [EMPTY; 4] {
                continue;
            }
            let at = ((oy as i32 + top) * ow + ox as i32 + left) as usize * 4;
            let px = &mut data[at..at + 4];
            if ids == [EDGE; 4] {
                px.copy_from_slice(&[RIM[0] as u8, RIM[1] as u8, RIM[2] as u8, 255]);
                continue;
            }
            let quad = oy * (pw + 1) + ox;
            let c0 = buf.flat[quad];
            let same = c0 != EMPTY
                && buf.flat[quad + 1] == c0
                && buf.flat[quad + pw + 1] == c0
                && buf.flat[quad + pw + 2] == c0;
            let first = oy * SS * w + ox * SS;
            let steps = [first, first + 1, first + w, first + w + 1].map(|i| buf.step[i]);
            if same && steps == [0; 4] && ids.iter().all(|i| *i < EDGE) {
                px.copy_from_slice(&[(c0 >> 16) as u8, (c0 >> 8) as u8, c0 as u8, 255]);
                continue;
            }
            let (mut col, mut cover) = ([0f32; 3], 0f32);
            for (n, id) in ids.into_iter().enumerate() {
                let c = match id {
                    EMPTY => continue,
                    EDGE => RIM,
                    _ => {
                        let (x, y) = (ox * SS + n % SS, oy * SS + n / SS);
                        let c = if same || n == 0 { c0 } else { paint(buf, x, y) };
                        let c = [
                            (c >> 16 & 255) as f32,
                            (c >> 8 & 255) as f32,
                            (c & 255) as f32,
                        ];
                        if steps[n] != 0 && edge(buf, x, y) {
                            [c[0] * 0.78, c[1] * 0.74, c[2] * 0.70]
                        } else {
                            c
                        }
                    }
                };
                cover += 1.;
                for i in 0..3 {
                    col[i] += c[i];
                }
            }
            let c = [col[0] / cover, col[1] / cover, col[2] / cover];
            over(px, c, cover / (SS * SS) as f32);
        }
    }
}

fn shadow(buf: &mut Buffers, scene: &Scene, out: &mut Pixmap, foot: (f32, f32), k: f32) {
    let st = TILT.sin();
    // Light falls from the upper left, so height slides the shadow right.
    let spots: Vec<_> = scene
        .blobs
        .iter()
        .map(|b| {
            let r = (b.r.0 + b.r.1 + b.r.2) / 3.;
            (
                foot.0 + (b.c.0 + b.c.1 * 0.30 + 2.) * k,
                foot.1 + (b.c.2 * st - b.c.1 * 0.05 + 2.5) * k,
                r * k * 0.95,
                r * k * 0.62,
            )
        })
        .collect();
    let pad = 9. * k + 4.;
    let edge = |v: f32, max: u32| (v.max(0.) as u32).min(max) as usize & !1;
    let (ow, oh) = (out.width(), out.height());
    let fold = |f: fn(&(f32, f32, f32, f32)) -> f32| spots.iter().map(f).fold(f32::MIN, f32::max);
    let left = edge(-fold(|s| s.2 - s.0) - pad, ow);
    let top = edge(-fold(|s| s.3 - s.1) - pad, oh);
    let right = edge(fold(|s| s.0 + s.2) + pad, ow);
    let bottom = edge(fold(|s| s.1 + s.3) + pad, oh);
    if right <= left || bottom <= top {
        return;
    }
    let (w, h) = ((right - left) / 2, (bottom - top) / 2);
    buf.soft.clear();
    buf.soft.resize(w * h, 0.);
    buf.soft2.clear();
    buf.soft2.resize(w * h, 0.);
    for &(x, y, rx, ry) in &spots {
        let (x, y) = ((x - left as f32) * 0.5, (y - top as f32) * 0.5);
        let (rx, ry) = (rx * 0.5, ry * 0.5);
        for py in (y - ry).max(0.) as usize..((y + ry).ceil().max(0.) as usize).min(h) {
            let v = (py as f32 + 0.5 - y) / ry;
            let half = rx * (1. - v * v).max(0.).sqrt();
            let a = (x - half).max(0.) as usize;
            let b = ((x + half).max(0.) as usize).min(w);
            if a < b {
                buf.soft[py * w + a..py * w + b].fill(1.);
            }
        }
    }
    let r = ((1.3 * k).round() as usize).max(1);
    blur(&mut buf.soft, &mut buf.soft2, w, h, r);
    let data = out.data_mut();
    for y in 0..h * 2 {
        for x in 0..w * 2 {
            let a = buf.soft[(y / 2) * w + x / 2];
            if a > 0.004 {
                let at = ((y + top) * ow as usize + x + left) * 4;
                over(&mut data[at..at + 4], [70., 80., 112.], a * 0.22);
            }
        }
    }
}
