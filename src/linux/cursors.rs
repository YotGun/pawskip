//! Tells pointers apart. Most programs name the pointer they show. For the
//! others its picture is compared with those of the installed themes.
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hidden,
    Arrow,
    Text,
    Link,
    Busy,
    /// Another everyday pointer, such as those for resizing.
    Known,
    /// Crosshairs, as in screenshots.
    Cross,
    /// Drawn by a program itself.
    Other,
}

/// Earlier entries win where a theme uses one picture for two names.
pub static NAMES: [(Kind, &[&str]); 6] = [
    (
        Kind::Arrow,
        &[
            "default",
            "left_ptr",
            "arrow",
            "top_left_arrow",
            // What a bare X server shows where nobody chose anything.
            "X_cursor",
        ],
    ),
    (Kind::Text, &["text", "xterm", "ibeam", "vertical-text"]),
    (
        Kind::Link,
        &["pointer", "hand2", "hand1", "hand", "pointing_hand"],
    ),
    (
        Kind::Busy,
        &[
            "wait",
            "watch",
            "progress",
            "left_ptr_watch",
            "half-busy",
            "clock",
        ],
    ),
    (
        Kind::Cross,
        &[
            "crosshair",
            "cross",
            "tcross",
            "cross_reverse",
            "diamond_cross",
            "cell",
            "plus",
            "color-picker",
            "target",
            "dotbox",
        ],
    ),
    (
        Kind::Known,
        &[
            "help",
            "question_arrow",
            "whats_this",
            "left_ptr_help",
            "context-menu",
            "move",
            "fleur",
            "all-scroll",
            "size_all",
            "grab",
            "openhand",
            "grabbing",
            "closedhand",
            "not-allowed",
            "no-drop",
            "dnd-no-drop",
            "crossed_circle",
            "forbidden",
            "circle",
            "copy",
            "dnd-copy",
            "alias",
            "dnd-link",
            "dnd-move",
            "dnd-ask",
            "dnd-none",
            "link",
            "zoom-in",
            "zoom-out",
            "col-resize",
            "row-resize",
            "ew-resize",
            "ns-resize",
            "nesw-resize",
            "nwse-resize",
            "n-resize",
            "s-resize",
            "e-resize",
            "w-resize",
            "ne-resize",
            "nw-resize",
            "se-resize",
            "sw-resize",
            "size_hor",
            "size_ver",
            "size_bdiag",
            "size_fdiag",
            "split_h",
            "split_v",
            "h_double_arrow",
            "v_double_arrow",
            "sb_h_double_arrow",
            "sb_v_double_arrow",
            "top_side",
            "bottom_side",
            "left_side",
            "right_side",
            "top_left_corner",
            "top_right_corner",
            "bottom_left_corner",
            "bottom_right_corner",
            "right_ptr",
            "up_arrow",
            "up-arrow",
            "pencil",
        ],
    ),
];

pub fn by_name(name: &str) -> Option<Kind> {
    let of = |all: &&(Kind, &[&str])| all.1.contains(&name);
    NAMES.iter().find(of).map(|all| all.0)
}

/// Where the picture of a pointer clicks, and its colors.
pub struct Picture<'a> {
    pub width: u32,
    pub height: u32,
    pub hot: (u32, u32),
    /// Blue, green, red and alpha from the lowest byte on.
    pub pixels: &'a [u32],
}
impl Picture<'_> {
    pub fn blank(&self) -> bool {
        self.pixels.iter().all(|p| p >> 24 == 0)
    }
    /// Nothing but the faint dots of the theme that hides the arrow.
    pub fn empty_arrow(&self) -> bool {
        self.pixels.iter().all(|p| p >> 24 < 40) && !self.blank()
    }
    /// The same for every picture with this outline, whatever its colors and
    /// wherever it clicks. Some desktops change the colors a little on the
    /// way, and others tell the place too late.
    fn outline(&self) -> u64 {
        let solid: Vec<u32> = self
            .pixels
            .iter()
            .map(|p| if p >> 24 > 127 { u32::MAX } else { 0 })
            .collect();
        let ink = || (0u32..).zip(&solid).filter(|(_, p)| **p > 0);
        let left = ink().map(|(i, _)| i % self.width).min().unwrap_or(0);
        let top = ink().map(|(i, _)| i / self.width).min().unwrap_or(0);
        let picture = Picture {
            pixels: &solid,
            hot: (left, top),
            ..*self
        };
        // Zero stands for no outline at all.
        picture.mark().rotate_left(1)
    }
    /// The same picture with its two colors as 1 and 2, in the order in which
    /// they appear. Programs color the pointers of the server as they like.
    fn plain(&self) -> Option<Vec<u32>> {
        let mut colors = vec![];
        let mut out = vec![];
        for p in self.pixels {
            if p >> 24 == 0 {
                out.push(0);
                continue;
            }
            let at = colors.iter().position(|c| c == p).unwrap_or_else(|| {
                colors.push(*p);
                colors.len() - 1
            });
            if at > 1 {
                return None;
            }
            out.push(0xff00_0001 + at as u32);
        }
        Some(out)
    }
    fn simple(&self) -> Option<u64> {
        let pixels = self.plain()?;
        let plain = Picture {
            pixels: &pixels,
            ..*self
        };
        Some(plain.mark())
    }
    /// The same for the same picture, whatever empty space is around it.
    fn mark(&self) -> u64 {
        let (w, h) = (self.width as usize, self.height as usize);
        let full = |x: usize, y: usize| self.pixels.get(y * w + x).is_some_and(|p| p >> 24 != 0);
        let xs = || (0..w).filter(|x| (0..h).any(|y| full(*x, y)));
        let ys = || (0..h).filter(|y| (0..w).any(|x| full(x, *y)));
        let (Some(l), Some(r), Some(t), Some(b)) =
            (xs().next(), xs().last(), ys().next(), ys().last())
        else {
            return 0;
        };
        let mut hash = DefaultHasher::new();
        (r - l, b - t).hash(&mut hash);
        (self.hot.0 as i64 - l as i64, self.hot.1 as i64 - t as i64).hash(&mut hash);
        for y in t..=b {
            self.pixels[y * w + l..=y * w + r].hash(&mut hash);
        }
        hash.finish()
    }
}

/// Every picture in a file of a pointer theme.
fn read(data: &[u8], mut each: impl FnMut(Picture, u32)) -> Option<()> {
    let int = |at: usize| {
        let four = data.get(at..at.checked_add(4)?)?;
        Some(u32::from_le_bytes(four.try_into().unwrap()))
    };
    if data.get(..4)? != b"Xcur" {
        return None;
    }
    let (head, count) = (int(4)? as usize, int(12)? as usize);
    for i in 0..count.min(4096) {
        let entry = head + i * 12;
        if int(entry)? != 0xfffd_0002 {
            continue;
        }
        let at = int(entry + 8)? as usize;
        let start = at.checked_add(int(at)? as usize)?;
        let (width, height) = (int(at + 16)?, int(at + 20)?);
        if width > 1024 || height > 1024 {
            continue;
        }
        let size = (width * height * 4) as usize;
        let pixels: Vec<u32> = data
            .get(start..start.checked_add(size)?)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from_le_bytes(*p))
            .collect();
        let picture = Picture {
            width,
            height,
            hot: (int(at + 24)?, int(at + 28)?),
            pixels: &pixels,
        };
        each(picture, int(entry + 4)?);
    }
    Some(())
}

/// The folders that hold themes, in the order in which they are searched.
pub fn folders() -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = vec![];
    if let Some(path) = std::env::var_os("XCURSOR_PATH") {
        all.extend(std::env::split_paths(&path));
    }
    all.extend(super::files::data().map(|f| f.join("icons")));
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        all.push(home.join(".icons"));
    }
    if let Some(path) = std::env::var_os("XDG_DATA_DIRS") {
        all.extend(std::env::split_paths(&path).map(|p| p.join("icons")));
    }
    for fixed in [
        "/usr/share/icons",
        "/usr/local/share/icons",
        "/run/current-system/sw/share/icons",
        "/usr/share/pixmaps",
    ] {
        all.push(fixed.into());
    }
    let mut seen = vec![];
    all.retain(|p| {
        let new = p.is_dir() && !seen.contains(p);
        seen.push(p.clone());
        new
    });
    all
}

/// One picture of a theme.
pub struct Loaded {
    pub width: u32,
    pub height: u32,
    pub hot: (u32, u32),
    pub pixels: Vec<u32>,
}
/// The picture with the closest size under the first of these names.
pub fn load(theme: Option<&str>, names: &[&str], size: u32) -> Option<Loaded> {
    let own = std::env::var("XCURSOR_THEME").unwrap_or("default".into());
    load_from(theme.unwrap_or(&own), names, size).or_else(|| load_from("Adwaita", names, size))
}
pub fn load_from(theme: &str, names: &[&str], size: u32) -> Option<Loaded> {
    search(theme, names, |data| closest(data, size))
}
/// The first file in the theme, or in those it builds on, that is of use.
fn search<T>(theme: &str, names: &[&str], take: impl Fn(&[u8]) -> Option<T>) -> Option<T> {
    let take = |name: &&str, folder: &Path| take(&std::fs::read(folder.join(name)).ok()?);
    let all = homes(theme);
    all.iter()
        .find_map(|folder| names.iter().find_map(|name| take(name, folder)))
}
/// Where the pictures of a theme are, and those of the themes it builds on.
fn homes(theme: &str) -> Vec<PathBuf> {
    let mut themes = vec![theme.to_string()];
    let mut all = vec![];
    let mut at = 0;
    while at < themes.len().min(16) {
        for folder in folders() {
            let theme = folder.join(&themes[at]);
            let about = std::fs::read_to_string(theme.join("index.theme")).unwrap_or_default();
            for line in about.lines() {
                let Some((key, value)) = line.split_once('=') else {
                    continue;
                };
                if key.trim() == "Inherits" {
                    for next in value.split([',', ';']).map(str::trim) {
                        if !next.is_empty() && !themes.iter().any(|t| t == next) {
                            themes.push(next.into());
                        }
                    }
                }
            }
            all.push(theme.join("cursors"));
        }
        at += 1;
    }
    all
}
/// Every pointer of a theme by name, in the file that is in use.
pub fn files(theme: &str) -> HashMap<std::ffi::OsString, PathBuf> {
    let mut all = HashMap::new();
    let others = ["default", "breeze_cursors", "Adwaita"];
    for home in homes(theme)
        .into_iter()
        .chain(others.into_iter().flat_map(homes))
    {
        for one in home.read_dir().into_iter().flatten().flatten() {
            all.entry(one.file_name()).or_insert(one.path());
        }
    }
    all
}
fn closest(data: &[u8], size: u32) -> Option<Loaded> {
    let mut best: Option<(u32, Loaded)> = None;
    read(data, |p, nominal| {
        let far = nominal.abs_diff(size);
        // Moving pointers have several pictures of one size.
        if best.as_ref().is_none_or(|b| far < b.0) {
            let one = Loaded {
                width: p.width,
                height: p.height,
                hot: p.hot,
                pixels: p.pixels.to_vec(),
            };
            best = Some((far, one));
        }
    })?;
    best.map(|b| b.1)
}
/// The size of one picture: its name, width, height and where it clicks.
type Frame = (u32, u32, u32, (u32, u32));
/// All sizes of the arrow in a theme.
pub fn frames(theme: &str) -> Vec<Frame> {
    let all = search(theme, NAMES[0].1, |data| {
        let mut all: Vec<Frame> = vec![];
        read(data, |p, name| {
            let new = all.iter().all(|f| f.0 != name);
            if new && p.width.min(p.height) >= 8 && p.width.max(p.height) <= 256 {
                all.push((name, p.width, p.height, p.hot));
            }
        });
        (!all.is_empty()).then_some(all)
    });
    all.unwrap_or(vec![(24, 24, 24, (4, 4))])
}
/// A file for a theme whose pointer nobody sees. Its few dots are so faint
/// that only this program finds them. The sizes are those of the real arrow,
/// since some desktops mix up the rows when the size changes.
pub fn nothing(frames: &[Frame]) -> Vec<u8> {
    let mut out = b"Xcur".to_vec();
    let mut put = |all: &[u32]| all.iter().for_each(|v| out.extend(v.to_le_bytes()));
    let count = frames.len() as u32;
    put(&[16, 0x10000, count]);
    let mut at = 16 + 12 * count;
    for (name, w, h, _) in frames {
        put(&[0xfffd_0002, *name, at]);
        at += 36 + w * h * 4;
    }
    for (name, w, h, hot) in frames {
        put(&[36, 0xfffd_0002, *name, 1, *w, *h, hot.0, hot.1, 0]);
        let mut pixels = vec![0u32; (w * h) as usize];
        let (left, top) = (hot.0.min(w - 4), hot.1.min(h - 4));
        for i in 0..16 {
            let (x, y) = (i % 4, i / 4);
            let light = (x + y) % 2 == 0;
            pixels[((top + y) * w + left + x) as usize] =
                if light { 0x0e0e_0e0e } else { 0x0e00_0000 };
        }
        put(&pixels);
    }
    out
}

pub type Marks = HashMap<u64, Kind>;
/// The pointers every X server has built in, by their place in its font.
pub const FONT: [(u8, &str); 32] = [
    (0, "X_cursor"),
    (2, "arrow"),
    (12, "bottom_left_corner"),
    (14, "bottom_right_corner"),
    (16, "bottom_side"),
    (24, "circle"),
    (30, "cross"),
    (32, "cross_reverse"),
    (34, "crosshair"),
    (36, "diamond_cross"),
    (40, "dotbox"),
    (52, "fleur"),
    (58, "hand1"),
    (60, "hand2"),
    (68, "left_ptr"),
    (70, "left_side"),
    (86, "pencil"),
    (90, "plus"),
    (92, "question_arrow"),
    (94, "right_ptr"),
    (96, "right_side"),
    (108, "sb_h_double_arrow"),
    (116, "sb_v_double_arrow"),
    (128, "target"),
    (130, "tcross"),
    (132, "top_left_arrow"),
    (134, "top_left_corner"),
    (136, "top_right_corner"),
    (138, "top_side"),
    (150, "watch"),
    (152, "xterm"),
    (26, "clock"),
];
/// The mark of a built in pointer, from where it has ink and where it has any
/// color at all.
pub fn font_mark(side: u32, hot: (u32, u32), ink: &[bool], solid: &[bool]) -> u64 {
    let pixels: Vec<u32> = ink
        .iter()
        .zip(solid)
        .map(|(i, s)| match (*i, *s) {
            (_, false) => 0,
            (true, _) => 0xff00_0000,
            _ => 0xffff_ffff,
        })
        .collect();
    let picture = Picture {
        width: side,
        height: side,
        hot,
        pixels: &pixels,
    };
    picture.simple().unwrap_or(0)
}
fn learn(theme: &Path, marks: &mut Marks) {
    let folder = theme.join("cursors");
    if !folder.is_dir() {
        return;
    }
    let mut done = vec![];
    for (kind, names) in NAMES {
        for name in names {
            let Ok(file) = folder.join(name).canonicalize() else {
                continue;
            };
            if done.contains(&file) {
                continue;
            }
            if let Ok(data) = std::fs::read(&file) {
                read(&data, |p, _| {
                    marks.entry(p.mark()).or_insert(kind);
                    marks.entry(p.outline()).or_insert(kind);
                });
            }
            done.push(file);
        }
    }
}

/// All pictures of the installed themes. They are read in the background when
/// the first pointer without a name shows up.
#[derive(Clone, Default)]
pub struct Themes {
    marks: Arc<Mutex<Option<Marks>>>,
    once: Arc<std::sync::Once>,
    /// Those of the server.
    pub font: Marks,
}
impl Themes {
    /// Nothing until the themes are read.
    pub fn find(&self, picture: &Picture) -> Option<Kind> {
        if picture.blank() {
            return Some(Kind::Hidden);
        }
        if let Some(kind) = picture.simple().and_then(|m| self.font.get(&m)) {
            return Some(*kind);
        }
        let all = self.marks.clone();
        self.once.call_once(|| {
            std::thread::spawn(move || {
                let mut marks = Marks::new();
                for folder in folders() {
                    let Ok(themes) = folder.read_dir() else {
                        continue;
                    };
                    for theme in themes.flatten() {
                        learn(&theme.path(), &mut marks);
                    }
                }
                *all.lock().unwrap() = Some(marks);
            });
        });
        let marks = self.marks.lock().unwrap();
        let marks = marks.as_ref()?;
        let known = marks.get(&picture.mark());
        let known = known.or_else(|| marks.get(&picture.outline()));
        Some(known.copied().unwrap_or(Kind::Other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A theme file with one picture.
    fn file(w: u32, h: u32, hot: (u32, u32), pixels: &[u32]) -> Vec<u8> {
        let mut out = b"Xcur".to_vec();
        for v in [16, 0x10000, 1, 0xfffd_0002, 24, 28] {
            out.extend(u32::to_le_bytes(v));
        }
        for v in [36, 0xfffd_0002, 24, 1, w, h, hot.0, hot.1, 0] {
            out.extend(u32::to_le_bytes(v));
        }
        for p in pixels {
            out.extend(p.to_le_bytes());
        }
        out
    }
    #[test]
    fn pictures_are_recognized() {
        let ink = 0xff00_0000;
        let small = [ink, 0, ink, ink];
        let mut marks = vec![];
        read(&file(2, 2, (0, 0), &small), |p, _| marks.push(p.mark())).unwrap();
        // The same picture with a border, as some programs send it.
        let wide = [0, 0, 0, 0, ink, 0, 0, ink, ink];
        let same = Picture {
            width: 3,
            height: 3,
            hot: (1, 1),
            pixels: &wide,
        };
        assert_eq!(marks, [same.mark()]);
        let other = Picture {
            hot: (2, 1),
            ..same
        };
        assert_ne!(marks, [other.mark()]);
        assert!(Picture {
            pixels: &[0; 9],
            ..other
        }
        .blank());
        // Two other colors still show the same pointer of the server.
        let show = |a: u32, b: u32| {
            let pixels = [a, b, b, a];
            let picture = Picture {
                width: 2,
                height: 2,
                hot: (0, 1),
                pixels: &pixels,
            };
            picture.simple()
        };
        assert_eq!(show(ink, u32::MAX), show(0xffff_0000, ink));
        let own = font_mark(2, (0, 1), &[true, false, false, true], &[true; 4]);
        assert_eq!(show(ink, u32::MAX), Some(own));
        assert!(FONT.iter().all(|f| by_name(f.1).is_some()));
    }
    #[test]
    fn broken_files_do_no_harm() {
        let whole = file(2, 2, (0, 0), &[1, 2, 3, 4]);
        for end in 0..whole.len() {
            read(&whole[..end], |_, _| {});
        }
        assert!(read(b"PNG", |_, _| {}).is_none());
    }
    #[test]
    fn the_empty_arrow_is_known() {
        let frames = [(24, 24, 24, (3, 1)), (48, 48, 40, (47, 2))];
        let own = closest(&nothing(&frames), 50).unwrap();
        assert_eq!((own.width, own.height, own.hot), (48, 40, (47, 2)));
        let picture = Picture {
            width: own.width,
            height: own.height,
            hot: own.hot,
            pixels: &own.pixels,
        };
        assert!(picture.empty_arrow() && !picture.blank());
        // A little darker on the way, but still the same shape.
        let (a, b) = (
            [0xff10_1010, 0, 0, 0xffff_ffff],
            [0xff0f_1010, 0, 0, 0xfffe_ffff],
        );
        let of = |pixels, hot| Picture {
            width: 2,
            height: 2,
            hot,
            pixels,
        };
        assert_eq!(of(&a, (0, 0)).outline(), of(&b, (1, 1)).outline());
        assert_ne!(of(&a, (0, 0)).mark(), of(&b, (0, 0)).mark());
        let c = [0, 0xff10_1010, 0xffff_ffff, 0];
        assert_ne!(of(&a, (0, 0)).outline(), of(&c, (0, 0)).outline());
    }
    #[test]
    fn names() {
        assert_eq!(by_name("left_ptr"), Some(Kind::Arrow));
        assert_eq!(by_name("xterm"), Some(Kind::Text));
        assert_eq!(by_name("crosshair"), Some(Kind::Cross));
        assert_eq!(by_name("something"), None);
        // No name may stand for two things.
        let mut all: Vec<_> = NAMES.iter().flat_map(|v| v.1).collect();
        let count = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), count);
    }
}
