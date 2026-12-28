//! Some desktops tell where the pointer is and not what it looks like. There a
//! tiny picture of the place under it is compared with the pointer theme and
//! forgotten at once.
use super::{
    arrow::Way,
    cursors::{self, Kind, Loaded},
    trace,
};
use std::{
    sync::{
        mpsc::{channel, Sender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

/// Takes a picture around this place, with the pointer in it or without.
pub type Camera = Box<dyn FnMut((f32, f32), f32, bool) -> Result<Shot, String> + Send>;

/// Finds out what the pointer looks like, on a thread of its own.
pub struct Shape {
    ask: Sender<(f32, f32, f32)>,
    found: Arc<Mutex<Found>>,
    last: (f32, f32),
    asked: Instant,
    moved: Instant,
}
#[derive(Clone, Copy)]
struct Found {
    kind: Kind,
    /// It is the arrow of the empty theme.
    bare: bool,
    busy: bool,
    /// KWin refuses until it has read the entry in the menu.
    works: bool,
    /// The empty theme is in use.
    hiding: bool,
    /// When the pointer came to where it is by now.
    since: Instant,
    /// When the last answer came.
    heard: Instant,
}
impl Shape {
    pub fn new(way: Option<Way>, mut camera: Camera) -> Self {
        let (ask, asks) = channel::<(f32, f32, f32)>();
        let found = Arc::new(Mutex::new(Found {
            kind: Kind::Arrow,
            bare: false,
            busy: false,
            works: false,
            hiding: false,
            since: Instant::now(),
            heard: Instant::now(),
        }));
        let all = found.clone();
        std::thread::spawn(move || {
            let mut theme = Theme::load(way, 1.);
            let mut strange: Option<Instant> = None;
            let mut riddles = 0;
            for (x, y, scale) in asks {
                if theme.scale != scale {
                    theme = Theme::load(way, scale);
                }
                let start = Instant::now();
                let mut answer = see(&mut camera, (x, y), scale, &theme.known);
                if let Ok(Some((Kind::Other, _))) = answer {
                    let hiding = all.lock().unwrap().hiding;
                    // Somebody may have chosen another theme.
                    if !hiding && theme.since.elapsed() > Duration::from_secs(10) {
                        theme = Theme::load(way, scale);
                    }
                    // Not every theme has pictures to compare. Whether this is
                    // its arrow shows as soon as that is hidden.
                    let recent = |t: Instant| t.elapsed() < Duration::from_secs(30);
                    if hiding {
                        strange = Some(Instant::now());
                    } else if !theme.complete && !strange.is_some_and(recent) {
                        answer = Ok(Some((Kind::Arrow, false)));
                    }
                }
                // A toy that comes to rest may look like another pointer.
                let riddle = matches!(answer, Ok(Some((Kind::Other, _))));
                riddles = if riddle { riddles + 1 } else { 0 };
                let mut now = all.lock().unwrap();
                now.busy = false;
                now.works |= answer.is_ok();
                match answer {
                    // The picture may be from before the last move.
                    Ok(Some((Kind::Hidden | Kind::Other, _)))
                        if now.since + Duration::from_millis(200) > start => {}
                    Ok(Some((Kind::Other, _))) if riddles < 4 => {}
                    Ok(None) => trace(|| "shape unclear".into()),
                    Ok(Some((kind, bare))) => {
                        (now.kind, now.bare) = (kind, bare);
                        now.heard = start;
                        trace(|| format!("shape {kind:?} empty={bare}"));
                    }
                    Err(e) => {
                        trace(|| format!("no picture: {e}"));
                        (now.kind, now.bare, now.works) = (Kind::Arrow, false, false);
                    }
                }
            }
        });
        Self {
            ask,
            found,
            last: (0., 0.),
            asked: Instant::now(),
            moved: Instant::now(),
        }
    }
    pub fn last(&self) -> (Kind, bool) {
        let now = self.found.lock().unwrap();
        (now.kind, now.bare)
    }
    /// The answer, if the question is not older than this.
    pub fn since(&self, start: Instant) -> Option<Kind> {
        let now = self.found.lock().unwrap();
        (now.works && now.heard >= start).then_some(now.kind)
    }
    pub fn works(&self) -> bool {
        self.found.lock().unwrap().works
    }
    /// The answer to the last question, while the next one is on its way.
    pub fn look(&mut self, at: (f32, f32), scale: f32, hiding: bool) -> (Kind, bool) {
        if at != self.last {
            self.last = at;
            self.moved = Instant::now();
        }
        let mut now = self.found.lock().unwrap();
        (now.since, now.hiding) = (self.moved, hiding);
        let still = self.moved.elapsed().as_millis();
        let wait = match (now.works, still) {
            (false, _) => 1500,
            (_, 0..400) => 90,
            (_, 400..5000) => 250,
            _ => 1000,
        };
        if !now.busy && self.asked.elapsed() > Duration::from_millis(wait) {
            now.busy = self.ask.send((at.0, at.1, scale)).is_ok();
            self.asked = Instant::now();
        }
        (now.kind, now.bare)
    }
}

/// The picture half a pixel further to the right or down.
fn between(one: &Loaded, right: bool, down: bool) -> Loaded {
    let wide = one.width as usize;
    let get = |x: usize, y: usize| one.pixels[y * wide + x];
    let mut pixels = vec![];
    for y in 0..one.height as usize {
        for x in 0..wide {
            let (left, up) = (
                x.saturating_sub(right as usize),
                y.saturating_sub(down as usize),
            );
            let four = [get(x, y), get(left, y), get(x, up), get(left, up)];
            let part = |at: u32| four.iter().map(|p| p >> at & 255).sum::<u32>() / 4;
            pixels.push(
                [24, 16, 8, 0]
                    .iter()
                    .fold(0, |all, at| all << 8 | part(*at)),
            );
        }
    }
    Loaded { pixels, ..*one }
}
/// How the pointers of the theme look at one scale.
struct Theme {
    scale: f32,
    known: Vec<(Kind, Loaded)>,
    /// Its own arrow is among them.
    complete: bool,
    since: Instant,
}
impl Theme {
    fn load(way: Option<Way>, scale: f32) -> Self {
        let (name, size) = way.unwrap_or(Way::Sway).real();
        let want = (size as f32 * scale).round() as u32;
        Self {
            scale,
            known: candidates(&name, want, scale),
            complete: cursors::load_from(&name, cursors::NAMES[0].1, want).is_some(),
            since: Instant::now(),
        }
    }
}
fn candidates(theme: &str, want: u32, scale: f32) -> Vec<(Kind, Loaded)> {
    let mut all = vec![];
    // The later ones are in use where the theme is missing or not complete.
    let themes = [theme, "default", "breeze_cursors", "Adwaita"];
    let each = |all: &'static (Kind, &[&str])| all.1.iter().map(|name| (all.0, name));
    for (kind, name) in cursors::NAMES.iter().flat_map(each) {
        for theme in themes {
            if let Some(picture) = cursors::load_from(theme, &[name], want) {
                let new = |v: &(Kind, Loaded)| v.1.pixels != picture.pixels;
                if picture.pixels.iter().any(|p| p >> 24 == 255) && all.iter().all(new) {
                    all.push((kind, picture));
                }
            }
        }
    }
    // With such a scale they are often between two pixels.
    if scale.fract() != 0. {
        let whole = all.len();
        for (right, down) in [(true, false), (false, true), (true, true)] {
            for i in 0..whole {
                all.push((all[i].0, between(&all[i].1, right, down)));
            }
        }
    }
    all
}

/// A small part of the screen.
pub struct Shot {
    pub wide: usize,
    pub pixels: Vec<[u8; 3]>,
    /// The pointer in it.
    pub at: (f32, f32),
}
/// Half of the picture, in units.
pub const REACH: f32 = 26.;
fn apart(a: [u8; 3], b: [u8; 3]) -> u8 {
    (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap_or(0)
}
/// Part of the pointer that has to be there.
const ENOUGH: f32 = 0.86;
/// How far it may have moved since the desktop told its place, in units.
const DRIFT: f32 = 3.;
/// How much of the pointer is there, from 0 to 1.
fn match_one(shot: &Shot, one: &Loaded, drift: i32) -> f32 {
    let place = |i: u32| ((i % one.width) as i32, (i / one.width) as i32);
    let color = |p: u32| [(p >> 16) as u8, (p >> 8) as u8, p as u8];
    let part = |want: &dyn Fn(u32) -> bool| -> Vec<(i32, i32, [u8; 3])> {
        let all = (0u32..).zip(&one.pixels).filter(|(_, p)| want(**p));
        all.map(|(i, p)| (place(i).0, place(i).1, color(*p)))
            .collect()
    };
    let light = |p: u32| color(p).iter().map(|c| *c as u32).sum::<u32>() > 380;
    // The outline and the inside each have to fit, or a black arrow would be
    // everywhere on a black page.
    let mut parts = vec![
        part(&|p| p >> 24 == 255 && light(p)),
        part(&|p| p >> 24 == 255 && !light(p)),
    ];
    let count = parts[0].len() + parts[1].len();
    parts.retain(|p| p.len() * 12 > count);
    if count < 6 {
        return 0.;
    }
    // With one color only, what is close to it has to be different.
    let around = std::cell::LazyCell::new(|| {
        let [only] = &parts[..] else {
            return None;
        };
        let own = only[only.len() / 2].2;
        // Many have a soft shadow.
        let mut empty = part(&|p| p >> 24 < 64);
        empty.retain(|(x, y, _)| {
            let close = |p: &(i32, i32, [u8; 3])| x.abs_diff(p.0).max(y.abs_diff(p.1)) < 3;
            only.iter().any(close)
        });
        empty.iter_mut().for_each(|p| p.2 = own);
        Some(empty)
    });
    let left = shot.at.0.round() as i32 - one.hot.0 as i32;
    let top = shot.at.1.round() as i32 - one.hot.1 as i32;
    let differ = |all: &[(i32, i32, [u8; 3])], dx: i32, dy: i32, most: usize| {
        let mut bad = 0;
        for (x, y, own) in all {
            let (x, y) = (left + dx + x, top + dy + y);
            let inside = x >= 0 && y >= 0 && x < shot.wide as i32;
            let there = shot.pixels.get(y as usize * shot.wide + x as usize);
            bad += !(inside && there.is_some_and(|t| apart(*t, *own) < 60)) as usize;
            if bad > most {
                return None;
            }
        }
        Some(bad)
    };
    let mut best = 0f32;
    let side = drift * 2 + 1;
    for i in 0..side * side {
        let (dx, dy) = (i % side - drift, i / side - drift);
        let bad: Option<usize> = parts
            .iter()
            .map(|p| differ(p, dx, dy, (p.len() as f32 * (1. - ENOUGH)) as usize))
            .sum();
        let Some(bad) = bad else {
            continue;
        };
        let same = |a: &Vec<_>| differ(a, dx, dy, a.len() * 2 / 3).is_some();
        if around.as_ref().is_some_and(same) {
            continue;
        }
        best = best.max(1. - bad as f32 / count as f32);
    }
    best
}
fn recognize(shot: &Shot, known: &[(Kind, Loaded)], drift: i32) -> Option<Kind> {
    let mut best = (0., None);
    for (kind, one) in known {
        let score = match_one(shot, one, drift);
        // A larger pointer that fits says more than a smaller one.
        let weight = score + (one.pixels.len() as f32).log2() * 0.002;
        if score > 0. && weight > best.0 {
            best = (weight, Some(*kind));
        }
    }
    best.1
}
fn see(
    camera: &mut Camera,
    at: (f32, f32),
    scale: f32,
    known: &[(Kind, Loaded)],
) -> Result<Option<(Kind, bool)>, String> {
    let shot = camera(at, scale, true)?;
    let drift = (DRIFT * scale).round() as i32;
    if let Some(kind) = recognize(&shot, known, drift) {
        return Ok(Some((kind, false)));
    }
    if woven(&shot, drift) {
        return Ok(Some((Kind::Arrow, true)));
    }
    let plain = camera(at, scale, false)?;
    if dots(&shot, &plain, drift) {
        return Ok(Some((Kind::Arrow, true)));
    }
    Ok(unknown(&shot, &plain))
}
/// Whether the dots of the empty arrow are in this one picture. On any page a
/// light dot is brighter than its dark neighbors by the same small step.
fn woven(shot: &Shot, drift: i32) -> bool {
    let (left, top) = (shot.at.0.round() as i32, shot.at.1.round() as i32);
    let get = |x: i32, y: i32| {
        let inside = x >= 0 && y >= 0 && x < shot.wide as i32;
        let at = y.max(0) as usize * shot.wide + x.max(0) as usize;
        shot.pixels.get(at).filter(|_| inside)
    };
    let step = |a: Option<&[u8; 3]>, b: Option<&[u8; 3]>| match (a, b) {
        (Some(a), Some(b)) => (0..3).all(|i| (9..=19).contains(&(a[i] as i32 - b[i] as i32))),
        _ => false,
    };
    let side = drift * 2 + 1;
    (0..side * side).any(|i| {
        let (left, top) = (left + i % side - drift, top + i / side - drift);
        let mut good = 0;
        for dot in 0..16 {
            let (x, y) = (dot % 4, dot / 4);
            let own = get(left + x, top + y);
            for (dx, dy) in [(1, 0), (0, 1)] {
                if x + dx < 4 && y + dy < 4 {
                    let next = get(left + x + dx, top + y + dy);
                    good += if (x + y) % 2 == 0 {
                        step(own, next)
                    } else {
                        step(next, own)
                    } as i32;
                }
            }
        }
        good >= 21
    })
}
/// Whether the faint dots of the empty arrow are there, see `cursors::nothing`.
/// This also works while something moves around them.
fn dots(shot: &Shot, plain: &Shot, drift: i32) -> bool {
    let (left, top) = (shot.at.0.round() as i32, shot.at.1.round() as i32);
    let side = drift * 2 + 1;
    (0..side * side).any(|i| {
        let (left, top) = (left + i % side - drift, top + i / side - drift);
        let (mut right, mut wrong) = (0, 0);
        for dot in 0..16 {
            let (x, y) = (dot % 4, dot / 4);
            let (px, py) = (left + x, top + y);
            if px < 0 || py < 0 || px >= shot.wide as i32 {
                return false;
            }
            let at = py as usize * shot.wide + px as usize;
            let (Some(a), Some(b)) = (shot.pixels.get(at), plain.pixels.get(at)) else {
                return false;
            };
            for (a, b) in a.iter().zip(b) {
                let more = *a as i32 - *b as i32;
                let more = if (x + y) % 2 == 0 { more } else { -more };
                match more {
                    2..=16 => right += 1,
                    -1..=1 => {}
                    _ => wrong += 1,
                }
            }
        }
        // White dots do not show on white, and black ones not on black.
        right >= 18 && wrong == 0
    })
}
/// What a pointer is that no theme has, from a picture without it.
fn unknown(shot: &Shot, plain: &Shot) -> Option<(Kind, bool)> {
    let side = shot.wide.max(1);
    let edge = (shot.pixels.len() / side, side / 13);
    let (mut faint, mut strong) = (0, 0);
    for (i, (a, b)) in shot.pixels.iter().zip(&plain.pixels).enumerate() {
        let inside = |v: usize, all: usize| (edge.1..all - edge.1).contains(&v);
        match apart(*a, *b) {
            0..2 => {}
            // Something moves behind the pointer, so nobody can tell.
            _ if !inside(i % side, side) || !inside(i / side, edge.0) => return None,
            2..24 => faint += 1,
            _ => strong += 1,
        }
    }
    Some(match (strong, faint) {
        (0, 0) => (Kind::Hidden, false),
        (0, _) => (Kind::Arrow, true),
        _ => (Kind::Other, false),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pointers_are_found_in_a_picture() {
        let shape = |rows: [&str; 4]| Loaded {
            width: 4,
            height: 4,
            hot: (1, 1),
            pixels: rows
                .concat()
                .chars()
                .map(|c| match c {
                    '#' => 0xff00_0000,
                    'o' => 0xffff_ffff,
                    _ => 0,
                })
                .collect(),
        };
        let arrow = shape(["o...", "oo..", "o#o.", "ooo."]);
        let text = shape([".oo.", ".##.", ".##.", ".oo."]);
        let known = [(Kind::Arrow, arrow), (Kind::Text, text)];
        let mut shot = Shot {
            wide: 20,
            pixels: vec![[90, 120, 200]; 400],
            at: (10., 9.4),
        };
        assert_eq!(recognize(&shot, &known, 1), None);
        let text = &known[1].1;
        for (i, p) in text.pixels.iter().enumerate().filter(|(_, p)| **p != 0) {
            shot.pixels[(9 + i / 4) * 20 + 9 + i % 4] = [*p as u8; 3];
        }
        assert_eq!(recognize(&shot, &known, 1), Some(Kind::Text));
        let half = between(&shape(["....", ".##.", ".##.", "...."]), true, false);
        let row = |y: usize| half.pixels[y * 4..][..4].to_vec();
        assert_eq!(row(1), [0, 0x7f00_0000, 0xff00_0000, 0x7f00_0000]);
        assert_eq!(row(0), [0; 4]);
        shot.pixels.fill([0; 3]);
        assert_eq!(recognize(&shot, &known, 1), None);
        let mut one = shape([".#..", ".#..", ".#..", ".#.."]);
        one.pixels.extend([0, 0xff00_0000, 0, 0].repeat(2));
        one.height = 6;
        let line = [(Kind::Text, one)];
        assert_eq!(recognize(&shot, &line, 1), None);
        // The edge of a window is no pointer either.
        for (i, p) in shot.pixels.iter_mut().enumerate() {
            *p = [if i / 20 < 11 { 0 } else { 255 }; 3];
        }
        assert_eq!(recognize(&shot, &line, 1), None);
        shot.pixels.fill([255; 3]);
        (8..14).for_each(|y| shot.pixels[y * 20 + 10] = [0; 3]);
        assert_eq!(recognize(&shot, &line, 1), Some(Kind::Text));

        let blank = || Shot {
            wide: 20,
            pixels: vec![[90, 120, 200]; 400],
            at: (10., 10.),
        };
        let with = |at: usize, by: u8| {
            let mut one = blank();
            one.pixels[at][0] += by;
            unknown(&one, &blank())
        };
        assert_eq!(unknown(&blank(), &blank()), Some((Kind::Hidden, false)));
        assert_eq!(with(210, 5), Some((Kind::Arrow, true)));
        assert_eq!(with(210, 90), Some((Kind::Other, false)));
        assert_eq!(with(3, 90), None);
        for page in [0u8, 90, 255] {
            let of = |arrow: bool| {
                let mut one = blank();
                one.pixels.fill([page; 3]);
                for dot in (0..16).filter(|_| arrow) {
                    let light = (dot % 4 + dot / 4) % 2 == 0;
                    let mixed = page as u32 * 241 / 255 + if light { 14 } else { 0 };
                    one.pixels[(11 + dot / 4) * 20 + 10 + dot % 4] = [mixed as u8; 3];
                }
                // Something else moves next to it.
                one.pixels[3] = [arrow as u8 * 200; 3];
                one
            };
            assert!(dots(&of(true), &of(false), 1), "{page}");
            assert!(!dots(&of(false), &of(false), 1));
            assert!(woven(&of(true), 1) && !woven(&of(false), 1), "{page}");
        }
    }
}
