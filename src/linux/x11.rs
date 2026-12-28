//! Sessions with an X server. Everything the pet needs is there for every
//! program, so this works the same as on Windows and macOS.
use super::{
    cursors::{self, Kind, Picture, Themes},
    files::NAME,
    trace, tray, Desk, Input, Look, ESCAPE, SIZE,
};
use crate::{
    app::{paw_input, Frame},
    model::Pt,
};
use rustix::fd::{AsFd, BorrowedFd};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use tiny_skia::Pixmap;
use x11rb::{
    connection::{Connection, RequestConnection},
    errors::{ConnectionError, ReplyError, ReplyOrIdError},
    protocol::{
        present::{self, ConnectionExt as _},
        randr::ConnectionExt as _,
        shape::{self, ConnectionExt as _},
        xfixes::{self, ConnectionExt as _},
        xinput::{self, ConnectionExt as _},
        xproto::{ConnectionExt as _, *},
        Event,
    },
    resource_manager,
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
    CURRENT_TIME, NONE,
};

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        WM_PROTOCOLS, WM_DELETE_WINDOW, WM_STATE,
        UTF8_STRING, MANAGER,
        _NET_WM_PING, _NET_WM_PID, _NET_WM_NAME, _NET_WM_ICON,
        _NET_WM_WINDOW_TYPE, _NET_WM_WINDOW_TYPE_NORMAL, _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_NOTIFICATION,
        _NET_WM_STATE, _NET_WM_STATE_FULLSCREEN,
        _NET_WM_MOVERESIZE, _NET_SUPPORTED, _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST, _NET_WM_STRUT, _NET_WM_STRUT_PARTIAL,
        _NET_CURRENT_DESKTOP, _NET_WORKAREA, _GTK_WORKAREAS_D0,
        _NET_FRAME_EXTENTS, _MOTIF_WM_HINTS,
        _NET_SYSTEM_TRAY_OPCODE, _XEMBED_INFO,
        _KDE_NET_WM_SHADOW,
    }
}

type Done<T = ()> = Result<T, Box<dyn std::error::Error>>;

/// A window that shows pictures.
struct Sheet {
    id: Window,
    gc: Gcontext,
    at: (i32, i32),
    size: (u32, u32),
    shown: bool,
    /// The pixels as the server wants them.
    pixels: Vec<u8>,
    outline: Vec<Rectangle>,
}
/// A mouse, a touchpad or a similar device.
#[derive(Clone, Copy)]
struct Wheel {
    device: u16,
    axis: u16,
    upright: bool,
    step: f32,
}
struct Monitor {
    at: [i32; 4],
    hz: f32,
}

pub struct X {
    c: RustConnection,
    root: Window,
    screen: usize,
    a: Atoms,
    argb: Option<(Visualid, Colormap)>,
    /// A program that blends windows is running. Without one, the edges of
    /// the pet are cut out instead.
    blends: bool,
    checked: Instant,
    pet: Sheet,
    toy: Sheet,
    page: Sheet,
    open: bool,
    scale: f32,
    monitors: Vec<Monitor>,
    /// The upper edges of panels at the bottom, with their left and right.
    ledges: Vec<[i32; 3]>,
    settled: Instant,
    here: usize,
    wheels: Vec<Wheel>,
    themes: Themes,
    kind: Option<Kind>,
    names: HashMap<Atom, Option<Kind>>,
    hidden: bool,
    over: bool,
    grabbed: Option<(i32, i32)>,
    dragging: bool,
    /// Pressed on a place that moves the panel, and not moved yet.
    held: bool,
    /// The window manager put a frame around the panel.
    framed: bool,
    at: (i32, i32),
    taps: u8,
    nudged: f32,
    keyed: Option<Instant>,
    down: Vec<u32>,
    keys: Vec<Vec<Keysym>>,
    first: u8,
    /// Something new may be in front of the pet.
    covered: bool,
    raised: Instant,
    /// The window that stays in front, whatever the pet does.
    stuck: Window,
    lid: bool,
    beats: u32,
    hands: [Cursor; 2],
    icon: Option<Sheet>,
    menu: Option<Menu>,
}
/// The menu of the old kind of tray icon.
struct Menu {
    sheet: Sheet,
    hot: Option<usize>,
    /// The button that opened it is still down.
    fresh: bool,
}
const ROW: f32 = 34.;
const MENU: (f32, f32) = (190., ROW * 3. + 25.);
/// The entry at this height.
fn row(y: f32) -> Option<usize> {
    let tops = [8., 8. + ROW, 17. + ROW * 2.];
    tops.iter().position(|t| (*t..*t + ROW).contains(&y))
}
fn draw_menu(scale: f32, hot: Option<usize>, paused: bool) -> Pixmap {
    use crate::draw::Canvas;
    let (w, h) = MENU;
    let mut page = Pixmap::new((w * scale) as u32, (h * scale) as u32).unwrap();
    let mut c = Canvas::new(&mut page, scale);
    c.rect(0., 0., w, h, 12., 0xe8d9c4);
    c.rect(1.2, 1.2, w - 2.4, h - 2.4, 10.8, 0xfffcf5);
    c.rect(12., 12. + ROW * 2., w - 24., 1.2, 0.6, 0xe8d9c4);
    let middle = if paused { "Resume" } else { "Pause" };
    for (i, label) in ["Open Pawskip", middle, "Quit Pawskip"].iter().enumerate() {
        let top = [8., 8. + ROW, 17. + ROW * 2.][i];
        if hot == Some(i) {
            c.rect(6., top, w - 12., ROW, 9., 0xf6dcd6);
        }
        c.text(18., top + 22.5, 16., label, 0x5a4030, false, 0.);
    }
    page
}

/// Turns red, green, blue and alpha around.
fn copy(from: &[u8], to: &mut Vec<u8>, solid: bool) {
    to.clear();
    to.reserve(from.len());
    for p in from.as_chunks::<4>().0 {
        let [r, g, b, a] = *p;
        if solid && a > 127 && a < 255 {
            // Without blending the edge has to have its full color.
            let full = |v: u8| (v as u32 * 255 / a as u32).min(255) as u8;
            to.extend([full(b), full(g), full(r), 255]);
        } else {
            to.extend([b, g, r, a]);
        }
    }
}
/// The solid part of a picture as rows of rectangles.
fn outline(rgba: &[u8], width: u32) -> Vec<Rectangle> {
    let mut all: Vec<Rectangle> = vec![];
    let mut last: Vec<usize> = vec![];
    for (y, row) in rgba.chunks_exact(width as usize * 4).enumerate() {
        let solid = |x: usize| row.get(x * 4 + 3).is_some_and(|a| *a > 127);
        let (mut x, mut now) = (0, vec![]);
        while x < width as usize {
            if !solid(x) {
                x += 1;
                continue;
            }
            let start = x;
            while x < width as usize && solid(x) {
                x += 1;
            }
            let (left, wide) = (start as i16, (x - start) as u16);
            // The same run as in the row above makes one taller rectangle.
            let above = last.iter().copied();
            let mut same = above.filter(|i| all[*i].x == left && all[*i].width == wide);
            if let Some(i) = same.next() {
                all[i].height += 1;
                now.push(i);
            } else {
                now.push(all.len());
                all.push(Rectangle {
                    x: left,
                    y: y as i16,
                    width: wide,
                    height: 1,
                });
            }
        }
        last = now;
    }
    all
}
fn fixed(v: xinput::Fp3232) -> f32 {
    v.integral as f32 + v.frac as f32 / 4294967296.
}
/// Programs where people write in full screen.
pub fn writes(class: &str) -> bool {
    const KNOWN: [&str; 38] = [
        "firefox",
        "librewolf",
        "waterfox",
        "zen",
        "chrom",
        "brave",
        "vivaldi",
        "opera",
        "edge",
        "epiphany",
        "falkon",
        "qutebrowser",
        "code",
        "codium",
        "cursor",
        "zed",
        "sublime",
        "jetbrains",
        "emacs",
        "vim",
        "gedit",
        "texteditor",
        "kate",
        "kwrite",
        "mousepad",
        "xed",
        "libreoffice",
        "soffice",
        "wps",
        "onlyoffice",
        "obsidian",
        "term",
        "konsole",
        "kitty",
        "ghostty",
        "tilix",
        "remmina",
        "nautilus",
    ];
    let class = class.to_ascii_lowercase();
    KNOWN.iter().any(|k| class.contains(k))
}

impl X {
    pub fn new() -> Result<Self, String> {
        Self::start().map_err(|e| format!("No connection to the X server: {e}"))
    }
    fn start() -> Done<Self> {
        let (c, screen) = x11rb::connect(None)?;
        let info = c.setup().roots[screen].clone();
        let root = info.root;
        let a = Atoms::new(&c)?.reply()?;
        c.xfixes_query_version(5, 0)?.reply()?;
        c.shape_query_version()?.reply()?;
        let input = c.xinput_xi_query_version(2, 2)?.reply();
        // The deep visual is the one with room for alpha.
        let deep = info.allowed_depths.iter().find(|d| d.depth == 32);
        let deep = deep.and_then(|d| {
            let fits = |v: &&Visualtype| v.class == VisualClass::TRUE_COLOR;
            d.visuals.iter().find(fits)
        });
        let argb = match deep {
            Some(visual) => {
                let map = c.generate_id()?;
                c.create_colormap(ColormapAlloc::NONE, map, root, visual.visual_id)?;
                Some((visual.visual_id, map))
            }
            None => None,
        };
        let events = EventMask::PROPERTY_CHANGE
            | EventMask::SUBSTRUCTURE_NOTIFY
            | EventMask::STRUCTURE_NOTIFY;
        let own = ChangeWindowAttributesAux::new().event_mask(events);
        c.change_window_attributes(root, &own)?;
        c.xfixes_select_cursor_input(root, xfixes::CursorNotifyMask::DISPLAY_CURSOR)?;
        use x11rb::protocol::randr::NotifyMask;
        let _ = c.randr_select_input(root, NotifyMask::SCREEN_CHANGE | NotifyMask::CRTC_CHANGE);
        if input.is_ok() {
            let mask = xinput::EventMask {
                deviceid: xinput::Device::ALL_MASTER.into(),
                mask: vec![
                    xinput::XIEventMask::RAW_MOTION
                        | xinput::XIEventMask::RAW_BUTTON_PRESS
                        | xinput::XIEventMask::RAW_KEY_PRESS
                        | xinput::XIEventMask::RAW_KEY_RELEASE,
                ],
            };
            let devices = xinput::EventMask {
                deviceid: xinput::Device::ALL.into(),
                mask: vec![xinput::XIEventMask::DEVICE_CHANGED | xinput::XIEventMask::HIERARCHY],
            };
            c.xinput_xi_select_events(root, &[mask, devices])?;
        }
        let database = resource_manager::new_from_default(&c)?;
        let loader = x11rb::cursor::Handle::new(&c, screen, &database)?.reply()?;
        let hands = [
            loader.load_cursor(&c, "left_ptr")?,
            loader.load_cursor(&c, "hand2")?,
        ];
        let blank = || Sheet {
            id: NONE,
            gc: NONE,
            at: (0, 0),
            size: (1, 1),
            shown: false,
            pixels: vec![],
            outline: vec![],
        };
        let mut x = Self {
            c,
            root,
            screen,
            a,
            argb,
            blends: false,
            checked: Instant::now(),
            pet: blank(),
            toy: blank(),
            page: blank(),
            open: false,
            scale: 1.,
            monitors: vec![],
            ledges: vec![],
            settled: Instant::now(),
            here: 0,
            wheels: vec![],
            themes: Themes::default(),
            kind: None,
            names: HashMap::new(),
            hidden: false,
            over: false,
            grabbed: None,
            dragging: false,
            held: false,
            framed: false,
            at: (0, 0),
            taps: 0,
            nudged: 0.,
            keyed: None,
            down: vec![],
            keys: vec![],
            first: 8,
            covered: false,
            raised: Instant::now(),
            stuck: NONE,
            lid: false,
            beats: 0,
            hands,
            icon: None,
            menu: None,
        };
        x.blends = x.blending();
        x.read_scale();
        x.read_monitors()?;
        x.read_keys()?;
        x.read_wheels();
        let _ = x.read_font();
        x.pet = x.overlay()?;
        x.toy = x.overlay()?;
        x.page = x.panel_window()?;
        if x.c.present_query_version(1, 0)?.reply().is_ok() {
            let id = x.c.generate_id()?;
            let mask = present::EventMask::COMPLETE_NOTIFY;
            x.c.present_select_input(id, x.pet.id, mask)?;
            x.beats = 1;
        }
        x.c.sync()?;
        Ok(x)
    }

    fn blending(&self) -> bool {
        let name = format!("_NET_WM_CM_S{}", self.screen);
        let owner = || -> Result<Window, ReplyError> {
            let atom = self.c.intern_atom(false, name.as_bytes())?.reply()?.atom;
            Ok(self.c.get_selection_owner(atom)?.reply()?.owner)
        };
        self.argb.is_some() && owner().is_ok_and(|o| o != NONE)
    }
    fn property(&self, window: Window, name: Atom) -> Vec<u32> {
        let all = self
            .c
            .get_property(false, window, name, AtomEnum::ANY, 0, 4096)
            .map(|v| v.reply());
        match all {
            Ok(Ok(v)) => v.value32().map(|v| v.collect()).unwrap_or_default(),
            _ => vec![],
        }
    }
    /// Desktops write the size of text here, which is the scale they use.
    fn read_scale(&mut self) {
        let dpi = resource_manager::new_from_default(&self.c)
            .ok()
            .and_then(|all| all.get_value::<f32>("Xft.dpi", "").ok().flatten())
            .unwrap_or(96.);
        self.scale = (dpi / 96.).clamp(0.5, 5.);
    }
    fn read_monitors(&mut self) -> Done {
        let info = &self.c.setup().roots[self.screen];
        let whole = [
            0,
            0,
            info.width_in_pixels as i32,
            info.height_in_pixels as i32,
        ];
        self.monitors.clear();
        if let Ok(all) = self.c.randr_get_monitors(self.root, true)?.reply() {
            let modes = self
                .c
                .randr_get_screen_resources_current(self.root)?
                .reply()?;
            for m in all.monitors {
                let mut hz = 60.;
                for output in m.outputs {
                    let info = self.c.randr_get_output_info(output, 0)?.reply()?;
                    if info.crtc == NONE {
                        continue;
                    }
                    let crtc = self.c.randr_get_crtc_info(info.crtc, 0)?.reply()?;
                    if let Some(mode) = modes.modes.iter().find(|m| m.id == crtc.mode) {
                        let dots = mode.htotal as f32 * mode.vtotal as f32;
                        if dots > 0. && mode.dot_clock > 0 {
                            hz = mode.dot_clock as f32 / dots;
                        }
                    }
                }
                let at = [m.x as i32, m.y as i32, m.width as i32, m.height as i32];
                if at[2] > 0 && at[3] > 0 {
                    self.monitors.push(Monitor { at, hz });
                }
            }
        }
        if self.monitors.is_empty() {
            // The size at the start may be out of date by now.
            let now = self.c.get_geometry(self.root)?.reply()?;
            let mut at = whole;
            at[2] = now.width as i32;
            at[3] = now.height as i32;
            self.monitors.push(Monitor { at, hz: 60. });
        }
        self.here = self.here.min(self.monitors.len() - 1);
        self.read_ledges();
        Ok(())
    }
    /// Panels tell how much of the screen they take.
    fn read_ledges(&mut self) {
        self.ledges.clear();
        self.settled = Instant::now();
        let Ok(Ok(whole)) = self.c.get_geometry(self.root).map(|v| v.reply()) else {
            return;
        };
        // One area for each display, as GNOME writes it.
        let areas = self.property(self.root, self.a._GTK_WORKAREAS_D0);
        for area in areas.as_chunks::<4>().0 {
            let [x, y, w, h] = area.map(|v| v as i32);
            self.ledges.push([y + h, x, x + w]);
        }
        for window in self.property(self.root, self.a._NET_CLIENT_LIST) {
            let part = self.property(window, self.a._NET_WM_STRUT_PARTIAL);
            let (high, left, right) = if part.len() >= 12 {
                (part[3] as i32, part[10] as i32, part[11] as i32 + 1)
            } else {
                match self.property(window, self.a._NET_WM_STRUT)[..] {
                    [_, _, _, high, ..] => (high as i32, 0, whole.width as i32),
                    _ => continue,
                }
            };
            if high > 0 {
                self.ledges.push([whole.height as i32 - high, left, right]);
            }
        }
    }
    fn read_keys(&mut self) -> Done {
        let setup = self.c.setup();
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        let map = self
            .c
            .get_keyboard_mapping(first, last - first + 1)?
            .reply()?;
        let per = map.keysyms_per_keycode.max(1) as usize;
        self.first = first;
        self.keys = map.keysyms.chunks(per).map(|k| k.to_vec()).collect();
        Ok(())
    }
    fn symbol(&self, code: u8, shift: bool) -> Keysym {
        let all = self.keys.get(code.wrapping_sub(self.first) as usize);
        let get = |i: usize| all.and_then(|k| k.get(i)).copied().unwrap_or(0);
        match get(shift as usize) {
            0 => get(0),
            key => key,
        }
    }
    /// Draws every pointer of the server once to know them again.
    fn read_font(&mut self) -> Done {
        const SIDE: u16 = 64;
        const MID: i16 = 32;
        let c = &self.c;
        let (font, sheet) = (c.generate_id()?, c.generate_id()?);
        c.open_font(font, b"cursor")?.check()?;
        c.create_pixmap(1, sheet, self.root, SIDE, SIDE)?;
        let gc = c.generate_id()?;
        let own = CreateGCAux::new().foreground(1).background(0).font(font);
        c.create_gc(gc, sheet, &own)?;
        let wipe = c.generate_id()?;
        c.create_gc(wipe, sheet, &CreateGCAux::new().foreground(0))?;
        let whole = Rectangle {
            x: 0,
            y: 0,
            width: SIDE,
            height: SIDE,
        };
        let first_bit_low = c.setup().bitmap_format_bit_order == ImageOrder::LSB_FIRST;
        let glyph = |code: u8| -> Done<Vec<bool>> {
            c.poly_fill_rectangle(sheet, wipe, &[whole])?;
            c.poly_text8(sheet, gc, MID, MID, &[1, 0, code])?;
            let image = c
                .get_image(ImageFormat::Z_PIXMAP, sheet, 0, 0, SIDE, SIDE, u32::MAX)?
                .reply()?;
            let row = image.data.len() / SIDE as usize;
            let mut out = vec![];
            for y in 0..SIDE as usize {
                for x in 0..SIDE as usize {
                    let byte = image.data[y * row + x / 8];
                    let bit = if first_bit_low { x % 8 } else { 7 - x % 8 };
                    out.push(byte >> bit & 1 == 1);
                }
            }
            Ok(out)
        };
        let mut marks = cursors::Marks::new();
        for (code, name) in cursors::FONT {
            // The shape behind the ink is always the next one.
            let (ink, solid) = (glyph(code)?, glyph(code + 1)?);
            let mid = MID as u32;
            let mark = cursors::font_mark(SIDE as u32, (mid, mid), &ink, &solid);
            if let Some(kind) = cursors::by_name(name) {
                marks.insert(mark, kind);
            }
        }
        for id in [gc, wipe] {
            c.free_gc(id)?;
        }
        c.free_pixmap(sheet)?;
        c.close_font(font)?;
        self.themes.font = marks;
        Ok(())
    }
    fn read_wheels(&mut self) {
        self.wheels.clear();
        let all = self
            .c
            .xinput_xi_query_device(xinput::Device::ALL)
            .map(|v| v.reply());
        let Ok(Ok(all)) = all else {
            return;
        };
        for info in all.infos {
            for class in info.classes {
                if let xinput::DeviceClassData::Scroll(s) = class.data {
                    self.wheels.push(Wheel {
                        device: info.deviceid,
                        axis: s.number,
                        upright: s.scroll_type == xinput::ScrollType::VERTICAL,
                        step: fixed(s.increment),
                    });
                }
            }
        }
    }

    /// Something above everything else that no click ever reaches.
    fn overlay(&self) -> Result<Sheet, ReplyOrIdError> {
        let sheet = self.sheet(1, 1, true)?;
        let kind = [self.a._NET_WM_WINDOW_TYPE_NOTIFICATION];
        self.c.change_property32(
            PropMode::REPLACE,
            sheet.id,
            self.a._NET_WM_WINDOW_TYPE,
            AtomEnum::ATOM,
            &kind,
        )?;
        // No program that blends windows should add a shadow of its own.
        self.name(sheet.id, "Pawskip companion")?;
        self.untouchable(&sheet)?;
        Ok(sheet)
    }
    fn untouchable(&self, sheet: &Sheet) -> Result<(), ConnectionError> {
        self.c.shape_rectangles(
            shape::SO::SET,
            shape::SK::INPUT,
            ClipOrdering::UNSORTED,
            sheet.id,
            0,
            0,
            &[],
        )?;
        Ok(())
    }
    fn sheet(&self, width: u16, height: u16, free: bool) -> Result<Sheet, ReplyOrIdError> {
        let id = self.c.generate_id()?;
        let own = CreateWindowAux::new()
            .background_pixmap(NONE)
            .border_pixel(0)
            .bit_gravity(Gravity::NORTH_WEST)
            .override_redirect(free as u32);
        let (depth, visual, own) = match self.argb {
            Some((visual, map)) => (32, visual, own.colormap(map)),
            None => (x11rb::COPY_DEPTH_FROM_PARENT, x11rb::COPY_FROM_PARENT, own),
        };
        self.c.create_window(
            depth,
            id,
            self.root,
            0,
            0,
            width,
            height,
            0,
            WindowClass::INPUT_OUTPUT,
            visual,
            &own,
        )?;
        let gc = self.c.generate_id()?;
        self.c.create_gc(gc, id, &CreateGCAux::new())?;
        Ok(Sheet {
            id,
            gc,
            at: (0, 0),
            size: (width as u32, height as u32),
            shown: false,
            pixels: vec![],
            outline: vec![],
        })
    }
    fn name(&self, window: Window, title: &str) -> Result<(), ConnectionError> {
        let set = |name: Atom, kind: Atom, text: &[u8]| {
            self.c
                .change_property8(PropMode::REPLACE, window, name, kind, text)
        };
        set(
            AtomEnum::WM_NAME.into(),
            AtomEnum::STRING.into(),
            title.as_bytes(),
        )?;
        set(self.a._NET_WM_NAME, self.a.UTF8_STRING, title.as_bytes())?;
        let class = format!("{NAME}\0{NAME}\0");
        set(
            AtomEnum::WM_CLASS.into(),
            AtomEnum::STRING.into(),
            class.as_bytes(),
        )?;
        Ok(())
    }
    fn panel_window(&self) -> Done<Sheet> {
        let sheet = self.sheet(8, 8, false)?;
        let (c, a, id) = (&self.c, &self.a, sheet.id);
        self.name(id, "Pawskip")?;
        let events = EventMask::BUTTON_PRESS
            | EventMask::BUTTON_RELEASE
            | EventMask::POINTER_MOTION
            | EventMask::ENTER_WINDOW
            | EventMask::LEAVE_WINDOW
            | EventMask::KEY_PRESS
            | EventMask::FOCUS_CHANGE
            | EventMask::EXPOSURE
            | EventMask::STRUCTURE_NOTIFY;
        let own = ChangeWindowAttributesAux::new()
            .event_mask(events)
            .cursor(self.hands[0]);
        c.change_window_attributes(id, &own)?;
        let set = |name: Atom, kind: Atom, all: &[u32]| {
            c.change_property32(PropMode::REPLACE, id, name, kind, all)
        };
        let atom = AtomEnum::ATOM.into();
        let number = AtomEnum::CARDINAL.into();
        set(a.WM_PROTOCOLS, atom, &[a.WM_DELETE_WINDOW, a._NET_WM_PING])?;
        set(a._NET_WM_PID, number, &[std::process::id()])?;
        set(a._NET_WM_WINDOW_TYPE, atom, &[a._NET_WM_WINDOW_TYPE_NORMAL])?;
        // No frame, because the panel draws its own.
        set(a._MOTIF_WM_HINTS, a._MOTIF_WM_HINTS, &[2, 0, 0, 0, 0])?;
        let mut icons = vec![];
        for size in [32, 48, 128] {
            icons.extend([size, size]);
            icons.extend(tray::picture(size).pixels().iter().map(|p| {
                let p = p.demultiply();
                u32::from_be_bytes([p.alpha(), p.red(), p.green(), p.blue()])
            }));
        }
        set(a._NET_WM_ICON, number, &icons)?;
        let host = rustix::system::uname();
        c.change_property8(
            PropMode::REPLACE,
            id,
            AtomEnum::WM_CLIENT_MACHINE,
            AtomEnum::STRING,
            host.nodename().to_bytes(),
        )?;
        Ok(sheet)
    }

    fn depth(&self) -> u8 {
        if self.argb.is_some() {
            32
        } else {
            self.c.setup().roots[self.screen].root_depth
        }
    }
    /// Copies a picture into its window or into a page that waits.
    fn paint(&self, sheet: &mut Sheet, to: Drawable, frame: &Frame, area: [i32; 4]) -> Done {
        let (w, h) = (frame.width as usize, frame.height as usize);
        let all = unsafe { std::slice::from_raw_parts(frame.rgba, w * h * 4) };
        let [left, top, right, bottom] = area.map(|v| v.max(0) as usize);
        let (right, bottom) = (right.min(w), bottom.min(h));
        if left >= right || top >= bottom {
            return Ok(());
        }
        let wide = right - left;
        let depth = self.depth();
        // One request has a limit, so large pictures go in slices.
        let most = (self.c.maximum_request_bytes().min(1 << 22) - 64) / (wide * 4);
        let mut part = std::mem::take(&mut sheet.pixels);
        let mut row = vec![];
        for start in (top..bottom).step_by(most.max(1)) {
            let end = (start + most.max(1)).min(bottom);
            row.clear();
            for y in start..end {
                row.extend_from_slice(&all[(y * w + left) * 4..(y * w + right) * 4]);
            }
            copy(&row, &mut part, !self.blends);
            self.c.put_image(
                ImageFormat::Z_PIXMAP,
                to,
                sheet.gc,
                wide as u16,
                (end - start) as u16,
                left as i16,
                start as i16,
                0,
                depth,
                &part,
            )?;
        }
        sheet.pixels = part;
        Ok(())
    }
    /// Cuts the window along its picture where nothing blends it.
    fn cut(&self, sheet: &mut Sheet, frame: &Frame) -> Done {
        let (w, h) = (frame.width as usize, frame.height as usize);
        let all = unsafe { std::slice::from_raw_parts(frame.rgba, w * h * 4) };
        let new = outline(all, frame.width);
        let plain = |all: &[Rectangle]| -> Vec<_> {
            all.iter().map(|r| (r.x, r.y, r.width, r.height)).collect()
        };
        if plain(&new) != plain(&sheet.outline) {
            self.c.shape_rectangles(
                shape::SO::SET,
                shape::SK::BOUNDING,
                ClipOrdering::UNSORTED,
                sheet.id,
                0,
                0,
                &new,
            )?;
            sheet.outline = new;
        }
        Ok(())
    }
    fn uncut(&self, sheet: &mut Sheet) -> Done {
        if !sheet.outline.is_empty() {
            self.c
                .shape_mask(shape::SO::SET, shape::SK::BOUNDING, sheet.id, 0, 0, NONE)?;
            sheet.outline.clear();
        }
        Ok(())
    }
    fn place(&self, sheet: &mut Sheet, at: (i32, i32), frame: &Frame) -> Done {
        // Without blending everybody would see the shape and the picture change
        // one after the other. So the picture waits elsewhere, and then all of
        // it happens in one go.
        let whole = [0, 0, frame.width as i32, frame.height as i32];
        let mut ready = None;
        if !frame.rgba.is_null() && !self.blends {
            let page = self.c.generate_id()?;
            let (w, h) = (frame.width as u16, frame.height as u16);
            self.c.create_pixmap(self.depth(), page, sheet.id, w, h)?;
            self.paint(sheet, page, frame, whole)?;
            self.c.grab_server()?;
            ready = Some(page);
        }
        let mut change = ConfigureWindowAux::new();
        let mut any = false;
        if sheet.at != at {
            change = change.x(at.0).y(at.1);
            sheet.at = at;
            any = true;
        }
        let size = (frame.width, frame.height);
        if !frame.rgba.is_null() && sheet.size != size {
            change = change.width(size.0).height(size.1);
            sheet.size = size;
            any = true;
        }
        if any {
            self.c.configure_window(sheet.id, &change)?;
        }
        if !frame.rgba.is_null() {
            if self.blends {
                self.uncut(sheet)?;
            } else {
                self.cut(sheet, frame)?;
            }
            // A window has to be on the screen before it keeps a picture.
            if !sheet.shown {
                self.c.map_window(sheet.id)?;
                let top = ConfigureWindowAux::new().stack_mode(StackMode::ABOVE);
                self.c.configure_window(sheet.id, &top)?;
                sheet.shown = true;
            }
            if let Some(page) = ready {
                let (w, h) = (size.0 as u16, size.1 as u16);
                self.c
                    .copy_area(page, sheet.id, sheet.gc, 0, 0, 0, 0, w, h)?;
                self.c.ungrab_server()?;
                self.c.free_pixmap(page)?;
            } else {
                self.paint(sheet, sheet.id, frame, whole)?;
            }
        }
        Ok(())
    }
    fn hide(&self, sheet: &mut Sheet) {
        if std::mem::take(&mut sheet.shown) {
            let _ = self.c.unmap_window(sheet.id);
        }
    }

    /// What the pointer looks like. The server remembers that even while the
    /// arrow is hidden.
    fn read_pointer(&mut self) -> Option<Kind> {
        let ask = self.c.xfixes_get_cursor_image_and_name();
        let image = ask.ok()?.reply().ok()?;
        let picture = Picture {
            width: image.width as u32,
            height: image.height as u32,
            hot: (image.xhot as u32, image.yhot as u32),
            pixels: &image.cursor_image,
        };
        if picture.blank() {
            return Some(Kind::Hidden);
        }
        let name = std::str::from_utf8(&image.name).unwrap_or_default();
        cursors::by_name(name).or_else(|| self.themes.find(&picture))
    }
    fn send(&self, to: Window, kind: Atom, data: [u32; 5]) -> Result<(), ConnectionError> {
        let event = ClientMessageEvent::new(32, to, kind, data);
        let mask = EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT;
        self.c.send_event(false, self.root, mask, event)?;
        Ok(())
    }

    fn handle(&mut self, event: Event, all: &mut Vec<Input>) -> Done {
        let points = |s: &Self, x: i16, y: i16| {
            let scale = s.density();
            (x as f32 / scale, y as f32 / scale)
        };
        match event {
            Event::Error(e) => trace(|| format!("X error {e:?}")),
            Event::PresentCompleteNotify(e) => {
                if e.kind == present::CompleteKind::NOTIFY_MSC {
                    all.push(Input::Beat);
                }
            }
            Event::XfixesCursorNotify(e) => {
                // Asking for the picture is only needed without a name.
                let known = match self.names.get(&e.name) {
                    Some(kind) => *kind,
                    None if e.name == NONE => None,
                    None => {
                        let name = self.c.get_atom_name(e.name)?.reply()?.name;
                        let kind = cursors::by_name(&String::from_utf8_lossy(&name));
                        self.names.insert(e.name, kind);
                        kind
                    }
                };
                self.kind = known;
            }
            Event::XinputRawMotion(e) => {
                let mut values = e.axisvalues.iter();
                let mut plain = e.axisvalues_raw.iter();
                let mut far = 0.;
                let (mut x, mut y) = (0., 0.);
                for axis in 0..e.valuator_mask.len() as u16 * 32 {
                    if e.valuator_mask[axis as usize / 32] >> (axis % 32) & 1 == 0 {
                        continue;
                    }
                    let (value, raw) = (values.next(), plain.next());
                    let of = |w: &&Wheel| w.device == e.sourceid && w.axis == axis;
                    if let (Some(w), Some(v)) = (self.wheels.iter().find(of), value) {
                        // One notch feels like 40 points. To the right is
                        // positive here, and the page moves the other way.
                        let turn = fixed(*v) / w.step * -40.;
                        if w.upright {
                            y += turn;
                        } else {
                            x += turn;
                        }
                    } else if let (true, Some(v)) = (axis < 2, raw) {
                        far += fixed(*v).abs().min(1000.);
                    }
                }
                self.nudged += far;
                all.push(Input::Moved);
                if x != 0. {
                    all.push(Input::Wheel(x, 0.));
                }
                if y != 0. {
                    all.push(Input::Wheel(0., y));
                }
            }
            Event::XinputRawButtonPress(e) => {
                // The server makes up clicks for devices that scroll smoothly.
                let made = e
                    .flags
                    .contains(xinput::PointerEventFlags::POINTER_EMULATED);
                match e.detail {
                    4 if !made => all.push(Input::Wheel(0., 40.)),
                    5 if !made => all.push(Input::Wheel(0., -40.)),
                    6 if !made => all.push(Input::Wheel(40., 0.)),
                    7 if !made => all.push(Input::Wheel(-40., 0.)),
                    1..=3 => {
                        // Left handed people swap the buttons.
                        let map = self.c.get_pointer_mapping()?.reply()?.map;
                        let button = map.get(e.detail as usize - 1).copied();
                        self.taps |= match button {
                            Some(1) => 1,
                            Some(2) => 4,
                            Some(3) => 2,
                            _ => 0,
                        };
                    }
                    _ => {}
                }
            }
            Event::XinputRawKeyPress(e) => {
                if !self.down.contains(&e.detail) {
                    self.down.push(e.detail);
                }
                self.keyed = Some(Instant::now());
            }
            Event::XinputRawKeyRelease(e) => self.down.retain(|k| *k != e.detail),
            Event::XinputHierarchy(_) | Event::XinputDeviceChanged(_) => self.read_wheels(),
            Event::RandrScreenChangeNotify(_) | Event::RandrNotify(_) => {
                self.read_monitors()?;
                self.read_scale();
            }
            Event::MappingNotify(_) => self.read_keys()?,
            Event::PropertyNotify(e) if e.window == self.root => {
                let a = &self.a;
                if e.atom == u32::from(AtomEnum::RESOURCE_MANAGER) {
                    self.read_scale();
                } else if [a._NET_WORKAREA, a._NET_CLIENT_LIST, a._GTK_WORKAREAS_D0]
                    .contains(&e.atom)
                {
                    self.read_ledges();
                }
            }
            Event::ClientMessage(e) if e.window == self.page.id => {
                let data = e.data.as_data32();
                if e.type_ == self.a.WM_PROTOCOLS && data[0] == self.a.WM_DELETE_WINDOW {
                    all.push(Input::Close);
                } else if e.type_ == self.a.WM_PROTOCOLS && data[0] == self.a._NET_WM_PING {
                    self.send(self.root, e.type_, data)?;
                }
            }
            Event::KeyPress(e) if e.event == self.page.id => {
                let shift = e.state.contains(KeyButMask::SHIFT);
                let key = match self.symbol(e.detail, shift) {
                    0xff1b => ESCAPE,
                    0xfe20 => 4,
                    0xff09 if shift => 4,
                    0xff09 => 3,
                    0x20 | 0xff0d | 0xff8d => 5,
                    0xff51 | 0xff54 | 0xff96 | 0xff99 => 6,
                    0xff53 | 0xff52 | 0xff98 | 0xff97 => 7,
                    _ => return Ok(()),
                };
                all.push(Input::Key(key));
            }
            Event::KeyPress(_) => all.push(Input::Shortcut),
            Event::MotionNotify(e) if e.event == self.page.id => {
                self.dragging = false;
                let far = |a: i16, b: i32| (a as i32 - b).abs();
                if self.held && far(e.root_x, self.at.0) + far(e.root_y, self.at.1) > 3 {
                    self.held = false;
                    self.start_drag()?;
                }
                if let Some(from) = self.grabbed {
                    // Without help from the window manager.
                    let at = (e.root_x as i32 - from.0, e.root_y as i32 - from.1);
                    let to = ConfigureWindowAux::new().x(at.0).y(at.1);
                    self.c.configure_window(self.page.id, &to)?;
                } else {
                    self.over = true;
                    let (x, y) = points(self, e.event_x, e.event_y);
                    all.push(Input::Mouse(0, x, y));
                }
            }
            Event::ButtonPress(e) if e.event == self.page.id => {
                self.at = (e.root_x as i32, e.root_y as i32);
                if e.detail == 1 {
                    let (x, y) = points(self, e.event_x, e.event_y);
                    all.push(Input::Mouse(1, x, y));
                }
            }
            Event::ButtonRelease(e) if e.event == self.page.id => {
                self.held = false;
                let moved = self.grabbed.take().is_some();
                if e.detail == 1 && !moved {
                    let (x, y) = points(self, e.event_x, e.event_y);
                    all.push(Input::Mouse(2, x, y));
                }
            }
            Event::EnterNotify(e) if e.event == self.page.id => {
                self.over = true;
                self.dragging = false;
            }
            Event::LeaveNotify(e) if e.event == self.page.id => {
                // A pressed button keeps the pointer here.
                if e.mode == NotifyMode::NORMAL || e.mode == NotifyMode::UNGRAB {
                    self.over = false;
                    all.push(Input::Left);
                }
            }
            Event::FocusIn(e) if e.event == self.page.id => all.push(Input::Focus(true)),
            Event::FocusOut(e) if e.event == self.page.id => all.push(Input::Focus(false)),
            Event::Expose(e) if e.window == self.page.id => {
                if e.count == 0 {
                    all.push(Input::Stale);
                }
            }
            Event::ConfigureNotify(e) if self.icon.as_ref().is_some_and(|i| i.id == e.window) => {
                if let Some(icon) = &mut self.icon {
                    icon.size = (e.width as u32, e.height as u32);
                }
            }
            Event::ConfigureNotify(e) => {
                let real = e.response_type & 0x80 != 0 || !self.framed;
                if e.window == self.page.id && real {
                    // Inside a frame only the window manager knows the place.
                    self.page.at = (e.x as i32, e.y as i32);
                } else if e.window == self.root {
                    self.read_monitors()?;
                }
                self.covered |= !self.own(e.window);
            }
            Event::ReparentNotify(e) if e.window == self.page.id => {
                self.framed = e.parent != self.root;
            }
            Event::MapNotify(e) => self.covered |= !self.own(e.window),
            Event::CirculateNotify(_) => self.covered = true,
            Event::UnmapNotify(e) if e.window == self.page.id && self.open => {
                self.over = false;
            }
            _ => self.tray_event(event, all)?,
        }
        Ok(())
    }
    fn own(&self, window: Window) -> bool {
        window == self.pet.id || window == self.toy.id
    }

    /// Everything about the front window that decides over the pet.
    fn look_front(&self) -> Done<(bool, bool)> {
        let front = match self.property(self.root, self.a._NET_ACTIVE_WINDOW)[..] {
            [id, ..] if id != NONE => id,
            _ => return Ok((false, false)),
        };
        if front == self.page.id {
            return Ok((false, false));
        }
        let class = self
            .c
            .get_property(false, front, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)?
            .reply()?
            .value;
        let writes = writes(&String::from_utf8_lossy(&class));
        let kind = self.property(front, self.a._NET_WM_WINDOW_TYPE);
        if kind.contains(&self.a._NET_WM_WINDOW_TYPE_DESKTOP) {
            return Ok((false, writes));
        }
        let size = self.c.get_geometry(front)?.reply()?;
        let at = self
            .c
            .translate_coordinates(front, self.root, 0, 0)?
            .reply()?;
        let (x, y) = (at.dst_x as i32, at.dst_y as i32);
        let [left, top, wide, high] = self.monitors[self.here].at;
        let (right, bottom) = (x + size.width as i32, y + size.height as i32);
        let state = self.property(front, self.a._NET_WM_STATE);
        if state.contains(&self.a._NET_WM_STATE_FULLSCREEN) {
            // It counts on the display that it is on.
            let mid = ((x + right) / 2, (y + bottom) / 2);
            let here = (left..left + wide).contains(&mid.0) && (top..top + high).contains(&mid.1);
            return Ok((here || x <= left && right >= left + wide, writes));
        }
        let frame = self.property(front, self.a._NET_FRAME_EXTENTS);
        let framed = frame.iter().any(|v| *v > 0);
        let covers =
            !framed && x <= left && y <= top && right >= left + wide && bottom >= top + high;
        Ok((covers, writes))
    }
    /// The first window in front of the pet.
    fn above(&self) -> Done<Window> {
        let all = self.c.query_tree(self.root)?.reply()?.children;
        let from = all.iter().position(|w| *w == self.pet.id).unwrap_or(0);
        for w in all[from..].iter().skip(1) {
            if self.own(*w) || self.menu.as_ref().is_some_and(|m| m.sheet.id == *w) {
                continue;
            }
            let Ok(info) = self.c.get_window_attributes(*w)?.reply() else {
                continue;
            };
            if info.map_state == MapState::VIEWABLE && info.class == WindowClass::INPUT_OUTPUT {
                return Ok(*w);
            }
        }
        Ok(NONE)
    }
    fn put_up(&mut self) -> Done {
        if !self.pet.shown && !self.toy.shown || !self.covered {
            return Ok(());
        }
        let first = self.above()?;
        if first == NONE {
            self.covered = false;
            self.stuck = NONE;
            self.lid = false;
            return Ok(());
        }
        // A lock screen covers everything and stays in front of everything.
        let size = self.c.get_geometry(first)?.reply();
        let whole = self.c.get_geometry(self.root)?.reply()?;
        self.lid = size.is_ok_and(|s| {
            s.x <= 0 && s.y <= 0 && s.width >= whole.width && s.height >= whole.height
        });
        if self.lid {
            return Ok(());
        }
        // Trying again right away helps only once something new is in the way.
        let pause = if first == self.stuck { 1000 } else { 40 };
        if self.raised.elapsed() < Duration::from_millis(pause) {
            return Ok(());
        }
        self.raised = Instant::now();
        let top = ConfigureWindowAux::new().stack_mode(StackMode::ABOVE);
        for sheet in [&self.pet, &self.toy] {
            if sheet.shown {
                self.c.configure_window(sheet.id, &top)?;
            }
        }
        self.stuck = first;
        Ok(())
    }
    fn start_drag(&mut self) -> Done {
        let (x, y) = self.at;
        let moves = self.property(self.root, self.a._NET_SUPPORTED);
        if moves.contains(&self.a._NET_WM_MOVERESIZE) {
            // The manager can only take over a pointer that nobody holds.
            self.c.ungrab_pointer(CURRENT_TIME)?;
            let data = [x as u32, y as u32, 8, 1, 1];
            self.send(self.page.id, self.a._NET_WM_MOVERESIZE, data)?;
            self.dragging = true;
        } else {
            let p = self
                .c
                .translate_coordinates(self.page.id, self.root, 0, 0)?
                .reply()?;
            self.grabbed = Some((x - p.dst_x as i32, y - p.dst_y as i32));
        }
        Ok(())
    }
    fn center(&mut self) -> (i32, i32) {
        let [x, y, w, h] = self.monitors[self.here].at;
        let size = self.page_size();
        (
            x + (w - size.0 as i32) / 2,
            y + ((h - size.1 as i32) / 2).max(0),
        )
    }
    fn page_size(&self) -> (u32, u32) {
        let scale = self.density();
        (
            (SIZE.0 * scale).round() as u32,
            (SIZE.1 * scale).round() as u32,
        )
    }
    fn set_page_size(&mut self, at: Option<(i32, i32)>) -> Done {
        let size = self.page_size();
        // It always has this one size.
        let (w, h) = (size.0 as i32, size.1 as i32);
        let hints = x11rb::properties::WmSizeHints {
            position: at.map(|at| {
                (
                    x11rb::properties::WmSizeHintsSpecification::ProgramSpecified,
                    at.0,
                    at.1,
                )
            }),
            min_size: Some((w, h)),
            max_size: Some((w, h)),
            ..Default::default()
        };
        hints.set_normal_hints(&self.c, self.page.id)?;
        let mut change = ConfigureWindowAux::new().width(size.0).height(size.1);
        if let Some(at) = at {
            change = change.x(at.0).y(at.1);
        }
        self.c.configure_window(self.page.id, &change)?;
        self.page.size = size;
        Ok(())
    }
}

impl Desk for X {
    fn fds(&self) -> Vec<BorrowedFd<'_>> {
        vec![self.c.stream().as_fd()]
    }
    fn pump(&mut self, all: &mut Vec<Input>) -> Result<(), String> {
        loop {
            match self.c.poll_for_event() {
                Ok(Some(event)) => {
                    // One window that is gone is no reason to stop.
                    let _ = self.handle(event, all);
                }
                Ok(None) => return Ok(()),
                Err(e) => return Err(format!("The X server is gone: {e}")),
            }
        }
    }
    fn flush(&mut self) {
        let _ = self.c.flush();
    }
    fn look(&mut self) -> Option<Look> {
        if self.checked.elapsed() > Duration::from_secs(2) {
            self.checked = Instant::now();
            let blends = self.blending();
            if blends != self.blends {
                self.blends = blends;
                // Everything has to be drawn the other way from now on.
                self.pet.shown = false;
                self.toy.shown = false;
                let _ = self.uncut(&mut Sheet {
                    outline: vec![Rectangle::default()],
                    ..self.page.bare()
                });
                self.page.outline.clear();
            }
        }
        let p = self.c.query_pointer(self.root).ok()?.reply().ok()?;
        if !p.same_screen {
            return None;
        }
        let (x, y) = (p.root_x as i32, p.root_y as i32);
        if self.kind.is_none() {
            self.kind = self.read_pointer();
        }
        let inside = |m: &Monitor| {
            let [l, t, w, h] = m.at;
            (l..l + w).contains(&x) && (t..t + h).contains(&y)
        };
        if let Some(i) = self.monitors.iter().position(inside) {
            self.here = i;
        }
        let at = self.monitors[self.here].at;
        let [left, top, wide, high] = at;
        let ledge = self
            .ledges
            .iter()
            .filter(|l| l[1] < left + wide && l[2] > left)
            .map(|l| l[0])
            .filter(|y| *y > top + high / 2 && *y < top + high)
            .min();
        let mask = u16::from(p.mask);
        let is = |bit: KeyButMask| mask & u16::from(bit) != 0;
        let mut buttons = 0;
        for (bit, button) in [
            (1, KeyButMask::BUTTON1),
            (2, KeyButMask::BUTTON3),
            (4, KeyButMask::BUTTON2),
        ] {
            buttons |= if is(button) { bit } else { 0 };
        }
        let held = buttons != 0;
        buttons |= std::mem::take(&mut self.taps);
        let special = [KeyButMask::CONTROL, KeyButMask::MOD1, KeyButMask::MOD4]
            .into_iter()
            .any(is);
        // A key that stays down keeps writing.
        let recent = |t: Instant| t.elapsed() < Duration::from_secs(1);
        let keyed = !special && (self.keyed.is_some_and(recent) || !self.down.is_empty());
        let any = |keys: &[u32]| keys.iter().any(|k| self.down.contains(k));
        Some(Look {
            at: Pt(x as f32, y as f32),
            screen: at.map(|v| v as f32),
            ledge: ledge.unwrap_or(0) as f32,
            unit: self.scale,
            scale: self.scale,
            // An unknown pointer is not there until its theme is read.
            kind: self.kind.unwrap_or(Kind::Other),
            buttons,
            held,
            keyed,
            // The places of WASD, whatever is printed on them.
            walks: (any(&[25, 38, 39, 40]), any(&[111, 113, 114, 116])),
            nudged: std::mem::take(&mut self.nudged),
            over: self.open && (self.over || self.dragging) || self.menu.is_some() || self.lid,
        })
    }
    fn front(&mut self) -> (bool, bool) {
        if self.settled.elapsed() > Duration::from_secs(5) {
            self.read_ledges();
        }
        self.look_front().unwrap_or_default()
    }
    fn pet(&mut self, at: Pt, frame: &Frame, _: f32) {
        let mut sheet = std::mem::replace(&mut self.pet, Sheet::none());
        let at = (at.0.round() as i32, at.1.round() as i32);
        let _ = self.place(&mut sheet, at, frame);
        self.pet = sheet;
    }
    fn toy(&mut self, at: Pt, frame: &Frame, _: f32) {
        let mut sheet = std::mem::replace(&mut self.toy, Sheet::none());
        let size = if frame.rgba.is_null() {
            sheet.size
        } else {
            (frame.width, frame.height)
        };
        let at = (
            (at.0 - size.0 as f32 / 2.).round() as i32,
            (at.1 - size.1 as f32 / 2.).round() as i32,
        );
        let _ = self.place(&mut sheet, at, frame);
        self.toy = sheet;
    }
    fn hide_pet(&mut self) {
        let mut sheet = std::mem::replace(&mut self.pet, Sheet::none());
        self.hide(&mut sheet);
        self.pet = sheet;
    }
    fn hide_toy(&mut self) {
        let mut sheet = std::mem::replace(&mut self.toy, Sheet::none());
        self.hide(&mut sheet);
        self.toy = sheet;
        if std::mem::take(&mut self.hidden) {
            let _ = self.c.xfixes_show_cursor(self.root);
        }
    }
    /// The server brings the arrow back by itself when this program ends, no
    /// matter how.
    fn hide_arrow(&mut self) -> bool {
        if !self.hidden {
            self.hidden = self.c.xfixes_hide_cursor(self.root).is_ok();
        }
        self.hidden
    }
    fn raise(&mut self) {
        let _ = self.put_up();
    }

    fn open(&mut self) {
        let work = || -> Done {
            let new = !self.open;
            // The display it was last on may be gone.
            let (x, y) = self.page.at;
            let seen = self.monitors.iter().any(|m| {
                let [l, t, w, h] = m.at;
                x < l + w && x + self.page.size.0 as i32 > l && y < t + h && y + 40 > t
            });
            let at = if new && (self.page.size.0 < 100 || !seen) {
                let p = self.c.query_pointer(self.root)?.reply()?;
                let (x, y) = (p.root_x as i32, p.root_y as i32);
                let under = |m: &Monitor| {
                    let [l, t, w, h] = m.at;
                    (l..l + w).contains(&x) && (t..t + h).contains(&y)
                };
                self.here = self.monitors.iter().position(under).unwrap_or(self.here);
                Some(self.center())
            } else {
                new.then_some(self.page.at)
            };
            if let Some(at) = at {
                self.set_page_size(Some(at))?;
                self.page.at = at;
            }
            self.open = true;
            self.c.map_window(self.page.id)?;
            let top = ConfigureWindowAux::new().stack_mode(StackMode::ABOVE);
            self.c.configure_window(self.page.id, &top)?;
            // Two is what a taskbar says, which every manager obeys.
            let active = self.a._NET_ACTIVE_WINDOW;
            self.send(self.page.id, active, [2, CURRENT_TIME, 0, 0, 0])?;
            if self.property(self.root, self.a._NET_SUPPORTED).is_empty() {
                self.c
                    .set_input_focus(InputFocus::PARENT, self.page.id, CURRENT_TIME)?;
            }
            Ok(())
        };
        let mut work = work;
        let _ = work();
    }
    fn close(&mut self) {
        if std::mem::take(&mut self.open) {
            let hide = || -> Done {
                self.c.unmap_window(self.page.id)?;
                // The window manager may have to hear it as well.
                let event = UnmapNotifyEvent {
                    response_type: UNMAP_NOTIFY_EVENT,
                    sequence: 0,
                    event: self.root,
                    window: self.page.id,
                    from_configure: false,
                };
                let mask = EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT;
                self.c.send_event(false, self.root, mask, event)?;
                Ok(())
            };
            let _ = hide();
            self.over = false;
            self.dragging = false;
        }
    }
    fn is_open(&self) -> bool {
        self.open
    }
    fn density(&self) -> f32 {
        let high = self.monitors[self.here].at[3] as f32;
        self.scale.min((high - 72.) / SIZE.1).max(0.5)
    }
    fn panel(&mut self, frame: &Frame, area: [i32; 4]) {
        if self.page.size != (frame.width, frame.height) {
            let _ = self.set_page_size(None);
        }
        let mut sheet = std::mem::replace(&mut self.page, Sheet::none());
        if !self.blends && sheet.outline.is_empty() {
            let _ = self.cut(&mut sheet, frame);
        }
        let to = sheet.id;
        let _ = self.paint(&mut sheet, to, frame, area);
        self.page = sheet;
    }
    fn drag(&mut self) {
        // A quick click must not hand the pointer to the window manager,
        // which would wait for a button that is up already.
        self.held = true;
    }
    fn hand(&mut self, on: bool) {
        let own = ChangeWindowAttributesAux::new().cursor(self.hands[on as usize]);
        let _ = self.c.change_window_attributes(self.page.id, &own);
    }
    fn place(&self) -> Option<[f64; 4]> {
        let at = self
            .c
            .translate_coordinates(self.page.id, self.root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        let size = self.page.size;
        let all = [at.dst_x as u32, at.dst_y as u32, size.0, size.1];
        Some(all.map(|v| v as i32 as f64))
    }

    fn shortcut(&mut self, on: bool) -> bool {
        // P, wherever the keyboard has it.
        let is_p = |k: &Vec<Keysym>| k.first() == Some(&0x70);
        let Some(code) = self.keys.iter().position(is_p) else {
            return false;
        };
        let code = code as u8 + self.first;
        let keys = ModMask::CONTROL | ModMask::M1;
        // Caps Lock and Num Lock count as part of the shortcut otherwise.
        let mut ok = true;
        for locks in [
            ModMask::from(0u16),
            ModMask::LOCK,
            ModMask::M2,
            ModMask::LOCK | ModMask::M2,
        ] {
            let mode = GrabMode::ASYNC;
            let done = if on {
                self.c
                    .grab_key(false, self.root, keys | locks, code, mode, mode)
            } else {
                self.c.ungrab_key(code, self.root, keys | locks)
            };
            ok &= done.is_ok_and(|v| v.check().is_ok());
        }
        if on && !ok {
            let _ = self.c.ungrab_key(code, self.root, ModMask::ANY);
        }
        ok
    }
    fn hz(&self) -> f32 {
        self.monitors[self.here].hz
    }
    fn beat(&mut self, skip: u32) -> bool {
        if self.beats == 0 || !self.pet.shown {
            return false;
        }
        self.beats = self.beats.wrapping_add(1).max(1);
        let ask = self
            .c
            .present_notify_msc(self.pet.id, self.beats, 0, skip.max(1) as u64, 0);
        ask.is_ok()
    }
    fn old_tray(&mut self, on: bool) {
        if on {
            let _ = self.dock();
        } else if let Some(icon) = self.icon.take() {
            let _ = self.c.destroy_window(icon.id);
        }
    }
}
impl Sheet {
    fn none() -> Self {
        Self {
            id: NONE,
            gc: NONE,
            at: (0, 0),
            size: (0, 0),
            shown: false,
            pixels: vec![],
            outline: vec![],
        }
    }
    /// The same window without its pictures.
    fn bare(&self) -> Self {
        Self {
            id: self.id,
            gc: self.gc,
            ..Self::none()
        }
    }
}

/// The older tray, where every icon is a small window. Simple panels and
/// window managers still have only this one.
impl X {
    fn tray_owner(&self) -> Done<Window> {
        let name = format!("_NET_SYSTEM_TRAY_S{}", self.screen);
        let atom = self.c.intern_atom(false, name.as_bytes())?.reply()?.atom;
        Ok(self.c.get_selection_owner(atom)?.reply()?.owner)
    }
    fn dock(&mut self) -> Done {
        let owner = self.tray_owner()?;
        if owner == NONE || self.icon.is_some() {
            return Ok(());
        }
        let side = (24. * self.scale).round() as u16;
        // The tray paints behind it, so it has the colors of the tray.
        let id = self.c.generate_id()?;
        let events = EventMask::BUTTON_PRESS | EventMask::EXPOSURE | EventMask::STRUCTURE_NOTIFY;
        let own = CreateWindowAux::new()
            .background_pixmap(x11rb::protocol::xproto::BackPixmap::PARENT_RELATIVE)
            .event_mask(events);
        let copy = x11rb::COPY_FROM_PARENT;
        let class = WindowClass::INPUT_OUTPUT;
        self.c
            .create_window(0, id, self.root, 0, 0, side, side, 0, class, copy, &own)?;
        let gc = self.c.generate_id()?;
        self.c.create_gc(gc, id, &CreateGCAux::new())?;
        self.name(id, "Pawskip")?;
        let info = self.a._XEMBED_INFO;
        self.c
            .change_property32(PropMode::REPLACE, id, info, info, &[0, 1])?;
        let data = [CURRENT_TIME, 0, id, 0, 0];
        let ask = ClientMessageEvent::new(32, owner, self.a._NET_SYSTEM_TRAY_OPCODE, data);
        self.c.send_event(false, owner, EventMask::NO_EVENT, ask)?;
        self.icon = Some(Sheet {
            id,
            gc,
            size: (side as u32, side as u32),
            ..Sheet::none()
        });
        Ok(())
    }
    /// Blends the icon into what the tray painted.
    fn draw_icon(&self, icon: &Sheet) -> Done {
        let (w, h) = (icon.size.0 as u16, icon.size.1 as u16);
        self.c.clear_area(false, icon.id, 0, 0, w, h)?;
        let all = u32::MAX;
        let under = self
            .c
            .get_image(ImageFormat::Z_PIXMAP, icon.id, 0, 0, w, h, all)?
            .reply()?;
        let mut pixels = under.data;
        if pixels.len() != w as usize * h as usize * 4 {
            return Ok(());
        }
        let side = w.min(h).max(8) as u32;
        let own = tray::picture(side);
        let (dx, dy) = ((w as u32 - side) / 2, (h as u32 - side) / 2);
        for (i, p) in own.pixels().iter().enumerate() {
            let (x, y) = (i as u32 % side + dx, i as u32 / side + dy);
            let at = ((y * w as u32 + x) * 4) as usize;
            let rest = 255 - p.alpha() as u32;
            for (to, from) in pixels[at..].iter_mut().zip([p.blue(), p.green(), p.red()]) {
                *to = (from as u32 + *to as u32 * rest / 255).min(255) as u8;
            }
        }
        let format = ImageFormat::Z_PIXMAP;
        self.c.put_image(
            format,
            icon.id,
            icon.gc,
            w,
            h,
            0,
            0,
            0,
            under.depth,
            &pixels,
        )?;
        Ok(())
    }
    fn show_menu(&mut self, hot: Option<usize>, at: Option<(i32, i32)>) -> Done {
        let scale = self.scale;
        let page = draw_menu(scale, hot, paw_input(10, 0., 0.) != 0);
        let frame = Frame {
            rgba: page.data().as_ptr(),
            width: page.width(),
            height: page.height(),
            x: 0.,
            y: 0.,
        };
        let mut menu = match self.menu.take() {
            Some(menu) => menu,
            None => {
                let sheet = self.sheet(1, 1, true)?;
                self.name(sheet.id, "Pawskip")?;
                Menu {
                    sheet,
                    hot,
                    fresh: true,
                }
            }
        };
        menu.hot = hot;
        let mut place = menu.sheet.at;
        if let Some((x, y)) = at {
            // It opens towards the middle of the display.
            let (w, h) = (page.width() as i32, page.height() as i32);
            let all = self.monitors.iter().map(|m| m.at);
            let [l, t, wide, high] = all
                .clone()
                .find(|[l, t, w, h]| (*l..l + w).contains(&x) && (*t..t + h).contains(&y))
                .unwrap_or(self.monitors[0].at);
            place.0 = x.min(l + wide - w).max(l);
            place.1 = if y > t + high / 2 { y - h } else { y };
        }
        self.place(&mut menu.sheet, place, &frame)?;
        if at.is_some() {
            let mask =
                EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION;
            let mode = GrabMode::ASYNC;
            let grab = self
                .c
                .grab_pointer(
                    false,
                    menu.sheet.id,
                    mask,
                    mode,
                    mode,
                    NONE,
                    self.hands[0],
                    CURRENT_TIME,
                )?
                .reply()?;
            if grab.status != GrabStatus::SUCCESS {
                self.c.destroy_window(menu.sheet.id)?;
                return Ok(());
            }
        }
        self.menu = Some(menu);
        Ok(())
    }
    fn tray_event(&mut self, event: Event, all: &mut Vec<Input>) -> Done {
        if let Some(menu) = &mut self.menu {
            let scale = self.scale;
            let size = menu.sheet.size;
            let over = |x: i16, y: i16| {
                let inside = x >= 0 && y >= 0 && (x as u32) < size.0 && (y as u32) < size.1;
                inside.then(|| row(y as f32 / scale)).flatten()
            };
            let id = menu.sheet.id;
            match event {
                Event::MotionNotify(e) if e.event == id => {
                    let hot = over(e.event_x, e.event_y);
                    if hot != menu.hot {
                        self.show_menu(hot, None)?;
                    }
                }
                Event::ButtonPress(e) if e.event == id => menu.fresh = false,
                Event::ButtonRelease(e) if e.event == id => {
                    let hit = over(e.event_x, e.event_y);
                    // Letting go of the first click keeps the menu open.
                    if std::mem::take(&mut menu.fresh) && hit.is_none() {
                        return Ok(());
                    }
                    self.menu = None;
                    self.c.ungrab_pointer(CURRENT_TIME)?;
                    self.c.destroy_window(id)?;
                    match hit {
                        Some(0) => all.push(Input::Show),
                        Some(1) => all.push(Input::Shortcut),
                        Some(_) => all.push(Input::Quit),
                        None => {}
                    }
                }
                _ => {}
            }
            return Ok(());
        }
        let Some(id) = self.icon.as_ref().map(|i| i.id) else {
            return Ok(());
        };
        match event {
            Event::Expose(e) if e.window == id && e.count == 0 => {
                if let Some(icon) = &self.icon {
                    self.draw_icon(icon)?;
                }
            }
            Event::ButtonPress(e) if e.event == id => match e.detail {
                1 => all.push(Input::Show),
                3 => self.show_menu(None, Some((e.root_x as i32, e.root_y as i32)))?,
                _ => {}
            },
            Event::DestroyNotify(e) if e.window == id => self.icon = None,
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn outlines_match_their_pictures() {
        let (w, h) = (7usize, 5usize);
        let rows = ["..###..", "..###..", ".##.##.", ".......", "#######"];
        let mut rgba = vec![];
        for c in rows.concat().chars() {
            rgba.extend([9, 9, 9, if c == '#' { 200 } else { 90 }]);
        }
        let all = outline(&rgba, w as u32);
        assert_eq!(all.len(), 4);
        for y in 0..h {
            for x in 0..w {
                let inside = all.iter().any(|r| {
                    (r.x as usize..r.x as usize + r.width as usize).contains(&x)
                        && (r.y as usize..r.y as usize + r.height as usize).contains(&y)
                });
                assert_eq!(inside, rgba[(y * w + x) * 4 + 3] > 127);
            }
        }
    }
    #[test]
    fn colors_arrive_in_order() {
        let mut out = vec![];
        copy(&[1, 2, 3, 255, 50, 0, 0, 128], &mut out, false);
        assert_eq!(out, [3, 2, 1, 255, 0, 0, 50, 128]);
        copy(&[50, 0, 0, 128], &mut out, true);
        assert_eq!(out, [0, 0, 99, 255]);
    }
    #[test]
    fn people_write_there() {
        assert!(writes("Navigator\0firefox\0"));
        assert!(writes("gnome-terminal-server\0Gnome-terminal\0"));
        assert!(!writes("steam_app_570\0steam_app_570\0"));
    }
}
