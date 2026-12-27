//! Composes the figure with the small hand drawn marks around it.
use crate::{
    coat::{Look, BUNNY},
    draw::Canvas,
    figure::{self, Act},
    model::{smooth, Settings},
    rig::{self, Frame3, Rot, OUTLINE, TILT, V},
    wear,
};
use tiny_skia::{Pixmap, Transform};

const MARK: u32 = 0x4b4f5e;
const RIM: u32 = 0xfaf2e6;

/// A picture that is just large enough for any pose, and the pixel its feet
/// stand on. `k` is pixels per model unit.
pub fn sprite(slot: &mut Option<Pixmap>, k: f32) -> (&mut Pixmap, (f32, f32)) {
    let ((w, h), foot) = frame(k);
    if slot
        .as_ref()
        .is_none_or(|p| p.width() != w || p.height() != h)
    {
        *slot = Pixmap::new(w, h);
    }
    let pix = slot.as_mut().unwrap();
    pix.data_mut().fill(0);
    (pix, foot)
}
/// The size of that picture and the pixel under the feet.
pub fn frame(k: f32) -> ((u32, u32), (f32, f32)) {
    let (w, h) = ((k * 220.).ceil() as u32, (k * 196.).ceil() as u32);
    ((w, h), ((w / 2) as f32, (k * 146.).round()))
}

/// `foot` is the pixel under the feet and `k` is pixels per model unit.
pub fn pet(pix: &mut Pixmap, s: Settings, a: &Act, foot: (f32, f32), k: f32) {
    let head = body(pix, s, a, foot, k);
    marks(pix, s, a, foot, k);
    moods(pix, s, a, head, foot, k);
}
/// Remembers the sleeping body and when it was drawn.
pub type Nap = Option<(Pixmap, f32)>;

/// Like `pet` for a sleeper. Breathing moves less than a pixel, so five body
/// drawings a second are plenty. The drifting letters keep the full rate.
pub fn napping(
    pix: &mut Pixmap,
    s: Settings,
    a: &Act,
    foot: (f32, f32),
    k: f32,
    nap: &mut Nap,
    now: f32,
) {
    match nap {
        Some((body, t)) if now - *t < 0.19 && body.data().len() == pix.data().len() => {
            pix.data_mut().copy_from_slice(body.data())
        }
        _ => {
            body(pix, s, a, foot, k);
            *nap = Some((pix.clone(), now));
        }
    }
    marks(pix, s, a, foot, k);
}
/// Returns the middle of the head on the page, in model units from the feet.
fn body(pix: &mut Pixmap, s: Settings, a: &Act, foot: (f32, f32), k: f32) -> (f32, f32) {
    let (scene, look) = figure::build(s, a);
    rig::render(&scene, &look, pix, foot, k, OUTLINE);
    let (st, ct) = TILT.sin_cos();
    (look.head.0, look.head.2 * st - look.head.1 * ct)
}
/// Small drawings that show how it feels.
fn moods(pix: &mut Pixmap, s: Settings, a: &Act, head: (f32, f32), foot: (f32, f32), k: f32) {
    let mut c = Canvas::new(pix, 1.);
    c.t = Transform::from_translate(foot.0, foot.1).pre_scale(k, k);
    let tint = |f: f32, c: u32| ((f.clamp(0., 1.) * 255.).max(1.) as u32) << 24 | c;
    let dust = smooth((a.brake - 0.25) * 2.) * (1. - a.drag);
    if dust > 0.05 {
        // Dust from the heels, thrown ahead.
        let (x, y) = (a.yaw.sin(), a.yaw.cos() * TILT.sin());
        for (i, side) in [(0, -1.), (1, 1.), (2, 0.3)] {
            let out = 33. + 9. * (1. - dust) + 5. * i as f32;
            let r = (2.2 + i as f32) * (0.5 + 0.7 * dust);
            let at = (x * out - y * 9. * side, y * out + x * 5. * side - 2.);
            c.dot(at.0, at.1, r, tint(dust * 0.9, 0xe9dccb));
        }
    }
    if a.dizzy > 0. && (a.tumble == 0. || a.tumble < 0.72) {
        // Stars circle above the head.
        for i in 0..4 {
            let o = a.t * 4.4 + i as f32 * 1.571;
            let (x, y) = (head.0 + 21. * o.cos(), head.1 - 24. + 6.5 * o.sin());
            let mut s = c.at(x, y, 0.8 + 0.2 * o.sin());
            s.tilt(a.t * 90. + i as f32 * 40.);
            let d = "M0-5.5 L1.6-1.700 L5.500-1.500 L2.500 1.100 L3.400 4.900 L0 2.800 L-3.400 4.900 L-2.500 1.100 L-5.500-1.500 L-1.600-1.700Z";
            s.line(d, 3.6, tint(a.dizzy * 1.6, RIM));
            s.shape(d, tint(a.dizzy * 1.6, 0xf3b93f));
        }
    }
    if a.love > 0.05 {
        for i in 0..3 {
            let u = (a.t * 0.8 + i as f32 / 3.).fract();
            let side = [-1., 1., 0.35][i];
            let x = head.0 + side * (15. + 7. * u) + 1.5 * (a.t * 4. + i as f32 * 2.).sin();
            let fade = smooth(u * 6.) * (1. - smooth((u - 0.6) * 2.6)) * a.love;
            let mut h = c.at(x, head.1 - 19. - 19. * u, 0.62 + 0.4 * u);
            h.tilt(side * 12.);
            let d = "M0 6 C-11-2-6-9 0-3.500 C6-9 11-2 0 6Z";
            h.line(d, 5., tint(fade, RIM));
            h.shape(d, tint(fade, 0xe8808c));
        }
        // Buzzing lines on both sides.
        let j = (a.t * 38.).sin();
        for side in [-1., 1.] {
            for (n, w) in [(0., 6.5), (1., 9.)] {
                let x = side * (36. + 5. * n + 0.8 * j);
                let d = format!("M{x} {} Q{} -24 {x} {}", -24. - w, x + side * 3.4, -24. + w);
                c.line(&d, 1.5, tint(a.love * 0.8, MARK));
            }
        }
    }
    if a.meow > 0. {
        let t = 1.3 - a.meow;
        let pop = smooth(t / 0.13) * (1. - smooth((t - 1.15) / 0.13));
        if pop > 0.02 {
            let side = if a.yaw < 0. { -1. } else { 1. };
            let wag = 1. + 0.05 * (a.t * 22.).sin();
            let mut b = c.at(head.0 + side * 8., head.1 - 41., pop * wag);
            for (grow, ink) in [(1.7, MARK), (0., RIM)] {
                b.dot(-side * 2., 19.5, 2. + grow, ink);
                b.dot(0., 13.5, 3. + grow, ink);
                b.ellipse(0., 0., 24. + grow, 11.5 + grow, ink);
            }
            let (word, size) = if s.pet == BUNNY {
                ("Squeak!", 11.5)
            } else {
                ("Meow!", 14.5)
            };
            b.text(0., size * 0.33, size, word, MARK, true, 0.5);
        }
    }
    if a.load > 0.05 {
        let on = (a.t * 9.) as i32 % 8;
        for i in 0..8 {
            let o = i as f32 * 0.785;
            let (x, y) = (head.0 + 7.2 * o.sin(), head.1 - 33. - 7.2 * o.cos());
            c.dot(x, y, 2.6, tint(a.load, RIM));
            let f = 1. - ((on - i).rem_euclid(8)) as f32 * 0.115;
            c.dot(x, y, 1.6, tint(a.load * f, MARK));
        }
    }
}
fn marks(pix: &mut Pixmap, s: Settings, a: &Act, foot: (f32, f32), k: f32) {
    let mut c = Canvas::new(pix, 1.);
    c.t = Transform::from_translate(foot.0, foot.1).pre_scale(k, k);
    if a.tap > 0.12 && a.tap < 0.33 {
        impact(&mut c, a);
    }
    if a.doze > 0.9 && a.lie > 0.9 && a.hush < 1. {
        let side = if a.yaw < 0. { 1. } else { -1. };
        let top = if s.hat == 1 { 62. } else { 40. };
        snore(
            &mut c.at(a.yaw.sin() * 13. + side * 3., -top, 1.),
            a.t,
            side,
            1. - a.hush,
        );
    }
}

fn impact(c: &mut Canvas, a: &Act) {
    let t = smooth((a.tap - 0.12) / 0.2);
    let mut p = c.at(a.ball.0, a.ball.1 * TILT.sin(), 1.);
    for (x, y, dx, dy) in [
        (-15., -4.5, -5., -0.6),
        (-14., 1.5, -4., 1.),
        (14., -2.5, 5., 1.2),
        (18., 1.6, 4., 1.6),
    ] {
        let (x, y) = (x + dx * 1.7 * t, y + dy * 1.7 * t);
        let l = 1. - 0.75 * t;
        p.line(&format!("M{x} {y}l{} {}", dx * l, dy * l), 1.9 * l, MARK);
    }
}

fn snore(c: &mut Canvas, t: f32, side: f32, show: f32) {
    // Three letters rise in turn, growing and then fading out.
    for i in 0..3 {
        let u = (t * 0.55 + i as f32 / 3.).fract();
        let s = 0.45 + 0.75 * u;
        let x = side * (5. + 17. * u) + 1.6 * (t * 2.2 + i as f32 * 2.).sin();
        let fade = smooth(u * 7.) * (1. - smooth((u - 0.66) * 3.2)) * show;
        let tint = |c: u32| ((fade * 255.).max(1.) as u32) << 24 | c;
        let mut z = c.at(x, -5. - 31. * u, s);
        z.tilt(side * 9.);
        let d = "M-4.6-5.4H4L-4.4 5.6H4.8";
        z.line(d, 6., tint(RIM));
        z.line(d, 2.5, tint(MARK));
    }
}

/// A calm three quarter head shot for menus and icons.
pub fn portrait(pix: &mut Pixmap, s: Settings, center: (f32, f32), k: f32) {
    let a = Act {
        yaw: 0.28,
        tap: 9.,
        startle: 9.,
        ball: (30., 60.),
        ..Act::default()
    };
    let (mut scene, look) = figure::build(s, &a);
    scene.blobs.retain(|b| b.group == 1 || b.group >= 10);
    let tall = if s.pet == BUNNY { 1.12 } else { 1. };
    icon(pix, &scene, look, center, (54. * k, 50. * k * tall), 3.);
}

fn icon(
    pix: &mut Pixmap,
    scene: &rig::Scene,
    look: Look,
    mid: (f32, f32),
    fit: (f32, f32),
    rim: f32,
) {
    // Center whatever was built inside the requested box.
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    let (st, ct) = TILT.sin_cos();
    for b in &scene.blobs {
        let (x, y) = (b.c.0, b.c.1 * ct - b.c.2 * st);
        let r = (b.r.0 + b.r.1 + b.r.2) / 3.;
        lo = (lo.0.min(x - r), lo.1.min(y - r));
        hi = (hi.0.max(x + r), hi.1.max(y + r));
    }
    let k = (fit.0 / (hi.0 - lo.0)).min(fit.1 / (hi.1 - lo.1));
    let foot = (
        mid.0 - (lo.0 + hi.0) * 0.5 * k,
        mid.1 + (lo.1 + hi.1) * 0.5 * k,
    );
    rig::render_flat(scene, &look, pix, foot, k, rim);
}
const PLAIN: Look = Look {
    pet: 0,
    lid: 0.,
    mouth: 0.,
    happy: 0.,
    dizzy: 0.,
    spin: 0.,
    head: V(0., 0., 0.),
};
fn front() -> Frame3 {
    Frame3 {
        o: V(0., 0., 0.),
        m: Rot::y(0.3),
    }
}
pub fn hat_icon(pix: &mut Pixmap, kind: usize, mid: (f32, f32), scale: f32) {
    let mut scene = rig::Scene::default();
    wear::hat(&mut scene, kind, front(), &Act::default());
    icon(pix, &scene, PLAIN, mid, (36. * scale, 37. * scale), 0.);
}
pub fn collar_icon(pix: &mut Pixmap, mid: (f32, f32), scale: f32) {
    let mut scene = rig::Scene::default();
    let root = front();
    let head = Frame3 {
        o: V(0., 22., 6.),
        ..root
    };
    wear::collar(
        &mut scene,
        Settings::default(),
        root,
        root.o,
        head,
        &Act::default(),
    );
    icon(pix, &scene, PLAIN, mid, (44. * scale, 32. * scale), 0.);
}
