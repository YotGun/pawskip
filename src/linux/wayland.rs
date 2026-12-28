//! Sessions with Wayland. The panel is a normal window, and the pet lies on a
//! layer above everything. Wayland tells no program about a pointer that is
//! somewhere else, so each family of desktops has its own `Eyes` for that.
use super::{
    capture, cursors,
    files::NAME,
    gnome::Gnome,
    kde::Kde,
    mice::Mice,
    shm::{Pages, Sheet},
    Desk, ESCAPE, SIZE,
};
pub use super::{Input, Look};
use crate::{app::Frame, model::Pt, ui::Note};
use rustix::fd::{AsFd, BorrowedFd};
use std::time::{Duration, Instant};
use wayland_client::{
    delegate_noop,
    globals::{registry_queue_init, GlobalList, GlobalListContents},
    protocol::{
        wl_callback::{self, WlCallback},
        wl_compositor::WlCompositor,
        wl_keyboard::{self, WlKeyboard},
        wl_output::{self, WlOutput},
        wl_pointer::{self, WlPointer},
        wl_region::WlRegion,
        wl_registry::{self, WlRegistry},
        wl_seat::{self, WlSeat},
        wl_shm::WlShm,
        wl_shm_pool::WlShmPool,
        wl_surface::WlSurface,
    },
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum,
};
use wayland_protocols::{
    ext::idle_notify::v1::client::{
        ext_idle_notification_v1::{self, ExtIdleNotificationV1},
        ext_idle_notifier_v1::ExtIdleNotifierV1,
    },
    wp::{
        cursor_shape::v1::client::{
            wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
            wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
        },
        fractional_scale::v1::client::{
            wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
            wp_fractional_scale_v1::{self, WpFractionalScaleV1},
        },
        viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
    },
    xdg::{
        decoration::zv1::client::{
            zxdg_decoration_manager_v1::ZxdgDecorationManagerV1,
            zxdg_toplevel_decoration_v1::{Mode, ZxdgToplevelDecorationV1},
        },
        shell::client::{
            xdg_surface::{self, XdgSurface},
            xdg_toplevel::{self, XdgToplevel},
            xdg_wm_base::{self, XdgWmBase},
        },
        xdg_output::zv1::client::{
            zxdg_output_manager_v1::ZxdgOutputManagerV1,
            zxdg_output_v1::{self, ZxdgOutputV1},
        },
    },
};
use wayland_protocols_wlr::{
    foreign_toplevel::v1::client::{
        zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1},
        zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1},
    },
    layer_shell::v1::client::{
        zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
        zwlr_layer_surface_v1::{self, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1},
    },
};

pub type Hand = QueueHandle<State>;

/// Knows what the pointer does while it is over other programs.
pub trait Eyes {
    fn fds(&self) -> Vec<BorrowedFd<'_>>;
    fn pump(&mut self, all: &mut Vec<Input>);
    /// Places and scales come from the desktop itself where it gives them.
    fn look(&mut self, state: &mut State) -> Option<Look>;
    fn front(&mut self) -> (bool, bool);
    /// False where the arrow stays visible.
    fn hide_arrow(&mut self) -> bool;
    fn show_arrow(&mut self);
    /// The pet is away, so the real arrow has to come back.
    fn rest(&mut self) {}
    /// The pointer theme, where `hide_arrow` puts another one in its place.
    fn theme(&self) -> Option<String> {
        None
    }
    fn shortcut(&mut self, on: bool) -> bool;
    fn beat(&mut self, _skip: u32) -> bool {
        false
    }
    /// The mouse itself tells about clicks and the wheel.
    fn exact(&mut self, _on: bool) {}
    /// The desktop that shows the pet by itself.
    fn stage(&mut self) -> Option<&mut dyn Stage> {
        None
    }
    fn note(&mut self) -> Option<Note> {
        None
    }
}
pub trait Stage {
    fn pet(&mut self, at: Pt, frame: &Frame, look: &Look);
    fn toy(&mut self, at: Pt, frame: &Frame, look: &Look);
    fn hide_pet(&mut self);
    fn hide_toy(&mut self);
}

/// One display.
pub struct Screen {
    id: u32,
    pub output: WlOutput,
    extra: Option<ZxdgOutputV1>,
    /// In the units of the desktop.
    pub at: [i32; 4],
    mode: [i32; 2],
    whole: i32,
    turned: bool,
    hz: f32,
    pub name: String,
}
impl Screen {
    pub fn id(&self) -> u32 {
        self.id
    }
    /// Pixels per unit.
    pub fn scale(&self) -> f32 {
        let wide = self.mode[self.turned as usize];
        if self.at[2] > 0 && wide > 0 && self.extra.is_some() {
            wide as f32 / self.at[2] as f32
        } else {
            self.whole as f32
        }
    }
    pub fn holds(&self, x: f32, y: f32) -> bool {
        let [l, t, w, h] = self.at.map(|v| v as f32);
        x >= l && y >= t && x < l + w && y < t + h
    }
    fn settle(&mut self) {
        // Without the extra protocol the size follows from the pixels.
        if self.extra.is_none() {
            let size = [
                self.mode[self.turned as usize],
                self.mode[!self.turned as usize],
            ];
            self.at[2] = size[0] / self.whole.max(1);
            self.at[3] = size[1] / self.whole.max(1);
        }
    }
}

/// Another window, as the desktop lists them.
struct Window {
    handle: ZwlrForeignToplevelHandleV1,
    class: String,
    /// Active and full screen.
    state: (bool, bool),
    outputs: Vec<WlOutput>,
}

/// Something on the top layer that no click ever reaches.
struct Veil {
    surface: WlSurface,
    layer: ZwlrLayerSurfaceV1,
    view: Option<WpViewport>,
    screen: u32,
    ready: bool,
    sheet: Sheet,
    /// The last picture and its size.
    last: (Vec<u8>, u32, u32),
    at: (i32, i32),
    shift: (i32, i32),
    size: (i32, i32),
    seen: bool,
    left: Option<Instant>,
}

struct Panel {
    surface: WlSurface,
    face: XdgSurface,
    window: XdgToplevel,
    _frame: Option<ZxdgToplevelDecorationV1>,
    view: Option<WpViewport>,
    ready: bool,
    sheet: Sheet,
    drawn: bool,
}

pub struct State {
    pub hand: Hand,
    pub shm: WlShm,
    compositor: WlCompositor,
    shell: XdgWmBase,
    layers: Option<ZwlrLayerShellV1>,
    views: Option<WpViewporter>,
    fractions: Option<WpFractionalScaleManagerV1>,
    frames: Option<ZxdgDecorationManagerV1>,
    places: Option<ZxdgOutputManagerV1>,
    shapes: Option<WpCursorShapeManagerV1>,
    pub seat: Option<WlSeat>,
    pub pointer: Option<WlPointer>,
    shape: Option<WpCursorShapeDeviceV1>,
    keyboard: Option<WlKeyboard>,
    pub screens: Vec<Screen>,
    windows: Vec<Window>,
    veils: [Option<Veil>; 2],
    panel: Option<Panel>,
    /// The scale of the panel, once the desktop told it.
    scale: Option<f32>,
    /// Which screen the pointer was on.
    here: u32,
    pub inputs: Vec<Input>,
    over: bool,
    dragging: bool,
    serial: (u32, u32),
    mouse: Pt,
    held: Option<Pt>,
    hot: bool,
    /// The pointer on the panel for desktops that do not draw it for us.
    glove: Option<(WlSurface, Pages, bool)>,
    /// The theme of that pointer, if the desktop does not wear it now.
    theme: Option<String>,
    shift: bool,
    /// A key that stays down, since when, and how often it counted.
    key: Option<(i32, Instant, u32)>,
    repeat: (u32, u32),
    left: u32,
    idle: Option<(ExtIdleNotifierV1, ExtIdleNotificationV1)>,
    /// When something was used after a short rest.
    pub stirred: Option<Instant>,
    pub capture: Option<capture::Capture>,
}

pub struct Way {
    conn: Connection,
    queue: EventQueue<State>,
    state: State,
    eyes: Option<Box<dyn Eyes>>,
    mice: Mice,
    last: Option<Look>,
    keyed: Option<Instant>,
    hidden: bool,
    fast: bool,
}

impl Way {
    pub fn new() -> Result<Self, String> {
        let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
        let (globals, mut queue) =
            registry_queue_init::<State>(&conn).map_err(|e| e.to_string())?;
        let hand = queue.handle();
        let mut state = State::new(&globals, &hand)?;
        // Once for the objects and once more for what they tell.
        for _ in 0..3 {
            queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
        }
        state.screens.iter_mut().for_each(Screen::settle);
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let desktop = desktop.to_ascii_lowercase();
        let eyes: Option<Box<dyn Eyes>> = if state.layers.is_none() {
            let gnome = desktop.contains("gnome") || desktop.contains("ubuntu");
            gnome
                .then(|| Gnome::new().map(|g| Box::new(g) as _))
                .flatten()
        } else if desktop.contains("kde") {
            Kde::new().map(|k| Box::new(k) as _)
        } else {
            capture::Outside::new(&globals, &mut state).map(|c| Box::new(c) as _)
        };
        let way = Self {
            conn,
            queue,
            state,
            eyes,
            mice: Mice::new(),
            last: None,
            keyed: None,
            hidden: false,
            fast: false,
        };
        Ok(way)
    }
    /// What the user should know or decide, if anything.
    fn needs(&mut self) -> Option<Note> {
        match &mut self.eyes {
            None => Some(Note::Blind),
            Some(eyes) => eyes.note().or_else(|| {
                let ask = self.mice.closed() && !super::files::answered();
                ask.then_some(Note::Mice)
            }),
        }
    }
}

impl State {
    fn new(globals: &GlobalList, hand: &Hand) -> Result<Self, String> {
        let missing = |e: wayland_client::globals::BindError| e.to_string();
        let mut state = Self {
            hand: hand.clone(),
            shm: globals.bind(hand, 1..=1, ()).map_err(missing)?,
            compositor: globals.bind(hand, 3..=6, ()).map_err(missing)?,
            shell: globals.bind(hand, 1..=5, ()).map_err(missing)?,
            layers: globals.bind(hand, 1..=4, ()).ok(),
            views: globals.bind(hand, 1..=1, ()).ok(),
            fractions: globals.bind(hand, 1..=1, ()).ok(),
            frames: globals.bind(hand, 1..=1, ()).ok(),
            places: globals.bind(hand, 1..=3, ()).ok(),
            shapes: globals.bind(hand, 1..=1, ()).ok(),
            seat: globals.bind(hand, 4..=7, ()).ok(),
            pointer: None,
            shape: None,
            keyboard: None,
            screens: vec![],
            windows: vec![],
            veils: [None, None],
            panel: None,
            scale: None,
            here: 0,
            inputs: vec![],
            over: false,
            dragging: false,
            serial: (0, 0),
            mouse: Pt(0., 0.),
            held: None,
            hot: false,
            glove: None,
            theme: None,
            shift: false,
            key: None,
            repeat: (25, 600),
            left: 0,
            idle: None,
            stirred: None,
            capture: None,
        };
        let _: Result<ZwlrForeignToplevelManagerV1, _> = globals.bind(hand, 1..=3, ());
        // The second version also counts input while a video plays.
        if let (Ok(all), Some(seat)) = (
            globals.bind::<ExtIdleNotifierV1, _, _>(hand, 1..=2, ()),
            &state.seat,
        ) {
            let one = if all.version() > 1 {
                all.get_input_idle_notification(120, seat, hand, ())
            } else {
                all.get_idle_notification(120, seat, hand, ())
            };
            state.idle = Some((all, one));
        }
        for global in globals.contents().clone_list() {
            if global.interface == WlOutput::interface().name {
                state.add_screen(globals.registry(), global.name, global.version);
            }
        }
        Ok(state)
    }
    fn add_screen(&mut self, registry: &WlRegistry, id: u32, version: u32) {
        let output: WlOutput = registry.bind(id, version.min(4), &self.hand, id);
        let extra = self.places.as_ref();
        let extra = extra.map(|p| p.get_xdg_output(&output, &self.hand, id));
        self.screens.push(Screen {
            id,
            output,
            extra,
            at: [0; 4],
            mode: [0; 2],
            whole: 1,
            turned: false,
            hz: 60.,
            name: String::new(),
        });
    }
    fn screen(&mut self, id: u32) -> Option<&mut Screen> {
        self.screens.iter_mut().find(|s| s.id == id)
    }
    fn at(&self) -> Option<&Screen> {
        let here = self.screens.iter().find(|s| s.id == self.here);
        here.or(self.screens.first())
    }
    /// How much smaller the panel has to be to fit, which is almost never.
    fn fit(&self) -> f32 {
        let high = self.at().map_or(0, |s| s.at[3]);
        if high > 0 {
            ((high as f32 - 72.) / SIZE.1).clamp(0.5, 1.)
        } else {
            1.
        }
    }

    fn veil(&mut self, which: usize, screen: u32) -> Option<&mut Veil> {
        if self.veils[which]
            .as_ref()
            .is_some_and(|v| v.screen != screen)
        {
            self.veils[which].take().map(Veil::end);
        }
        if self.veils[which].is_none() {
            let output = &self.screens.iter().find(|s| s.id == screen)?.output;
            let hand = &self.hand;
            let surface = self.compositor.create_surface(hand, ());
            let layer = self.layers.as_ref()?.get_layer_surface(
                &surface,
                Some(output),
                Layer::Overlay,
                "pawskip".into(),
                hand,
                which,
            );
            let view = self.views.as_ref();
            let view = view.map(|v| v.get_viewport(&surface, hand, ()));
            let nothing = self.compositor.create_region(hand, ());
            surface.set_input_region(Some(&nothing));
            nothing.destroy();
            layer.set_anchor(Anchor::Top | Anchor::Left);
            // Panels do not push it away.
            layer.set_exclusive_zone(-1);
            layer.set_keyboard_interactivity(KeyboardInteractivity::None);
            self.veils[which] = Some(Veil {
                surface,
                layer,
                view,
                screen,
                ready: false,
                sheet: Sheet::default(),
                last: (vec![], 0, 0),
                at: (i32::MIN, 0),
                shift: (0, 0),
                size: (0, 0),
                seen: false,
                left: None,
            });
        }
        self.veils[which].as_mut()
    }
    /// Shows one of the two with its upper left corner here.
    fn show(&mut self, which: usize, at: Pt, frame: &Frame, scale: f32) {
        let middle = Pt(at.0, at.1);
        let on = self.screens.iter().find(|s| s.id == self.here);
        let Some(on) = on.or(self.screens.first()) else {
            return;
        };
        let (id, left, top) = (on.id, on.at[0] as f32, on.at[1] as f32);
        let (shm, hand) = (self.shm.clone(), self.hand.clone());
        let Some(veil) = self.veil(which, id) else {
            return;
        };
        let fresh = !frame.rgba.is_null();
        if fresh {
            let size = (frame.width * frame.height * 4) as usize;
            let all = unsafe { std::slice::from_raw_parts(frame.rgba, size) };
            veil.last.0.clear();
            veil.last.0.extend_from_slice(all);
            (veil.last.1, veil.last.2) = (frame.width, frame.height);
        }
        // Surfaces move in whole units. The pixels in between are part of
        // the picture.
        let spot = (middle.0 - left, middle.1 - top);
        let whole = (spot.0.floor(), spot.1.floor());
        let shift = (
            ((spot.0 - whole.0) * scale).round() as i32,
            ((spot.1 - whole.1) * scale).round() as i32,
        );
        let at = (whole.0 as i32, whole.1 as i32);
        let dirty = fresh || shift != veil.shift || !veil.seen;
        veil.shift = shift;
        veil.left = None;
        let units = |v: u32| ((v as f32 + scale.ceil()) / scale).ceil() as i32;
        let size = (units(veil.last.1), units(veil.last.2));
        let mut change = false;
        if size != veil.size {
            veil.size = size;
            veil.layer.set_size(size.0 as u32, size.1 as u32);
            change = true;
        }
        if at != veil.at {
            veil.at = at;
            veil.layer.set_margin(at.1, 0, 0, at.0);
            change = true;
        }
        if veil.ready && dirty {
            veil.paint(&shm, &hand, scale);
            change = true;
        }
        if change {
            veil.surface.commit();
        }
    }
    fn hide(&mut self, which: usize) {
        if let Some(veil) = &mut self.veils[which] {
            if std::mem::take(&mut veil.seen) {
                veil.blank(&self.shm, &self.hand);
            }
            veil.left.get_or_insert_with(Instant::now);
        }
    }
    /// A surface that shows nothing still costs a game something.
    fn tidy(&mut self) {
        for veil in &mut self.veils {
            let old = |t: Instant| t.elapsed() > Duration::from_secs(1);
            if veil.as_ref().is_some_and(|v| v.left.is_some_and(old)) {
                veil.take().map(Veil::end);
            }
        }
    }

    fn open(&mut self) {
        self.close();
        let hand = &self.hand;
        let surface = self.compositor.create_surface(hand, ());
        let face = self.shell.get_xdg_surface(&surface, hand, ());
        let window = face.get_toplevel(hand, ());
        window.set_title("Pawskip".into());
        window.set_app_id(NAME.into());
        let fit = self.fit();
        let (w, h) = ((SIZE.0 * fit) as i32, (SIZE.1 * fit) as i32);
        window.set_min_size(w, h);
        window.set_max_size(w, h);
        let frame = self.frames.as_ref().map(|all| {
            let one = all.get_toplevel_decoration(&window, hand, ());
            one.set_mode(Mode::ClientSide);
            one
        });
        if let Some(all) = &self.fractions {
            all.get_fractional_scale(&surface, hand, ());
        }
        let view = self.views.as_ref();
        let view = view.map(|v| v.get_viewport(&surface, hand, ()));
        surface.commit();
        self.panel = Some(Panel {
            surface,
            face,
            window,
            _frame: frame,
            view,
            ready: false,
            sheet: Sheet::default(),
            drawn: false,
        });
    }
    fn close(&mut self) {
        if let Some(panel) = self.panel.take() {
            panel._frame.iter().for_each(|f| f.destroy());
            panel.window.destroy();
            panel.face.destroy();
            panel.view.iter().for_each(|v| v.destroy());
            panel.surface.destroy();
        }
        (self.over, self.dragging, self.key, self.held) = (false, false, None, None);
    }
    fn density(&self) -> f32 {
        let scale = self.scale.or(self.at().map(|s| s.scale()));
        scale.unwrap_or(1.) * self.fit()
    }
    /// The hand or the arrow while the pointer is over the panel.
    fn wear(&mut self) {
        if !self.over {
            return;
        }
        if let (Some(shape), None) = (&self.shape, &self.theme) {
            let one = if self.hot {
                Shape::Pointer
            } else {
                Shape::Default
            };
            shape.set_shape(self.serial.0, one);
            return;
        }
        let Some(pointer) = &self.pointer else {
            return;
        };
        let names: &[&str] = if self.hot {
            &["pointer", "hand2", "hand1"]
        } else {
            &["default", "left_ptr"]
        };
        let whole = self.at().map_or(1, |s| s.scale().ceil() as i32);
        let old = self.glove.take();
        let surface = match old {
            Some((surface, _, hot)) if hot != self.hot => surface,
            Some(same) => {
                pointer.set_cursor(self.serial.0, Some(&same.0), 0, 0);
                same.0
            }
            None => self.compositor.create_surface(&self.hand, ()),
        };
        let theme = self.theme.as_deref();
        let Some(own) = cursors::load(theme, names, 24 * whole as u32) else {
            return;
        };
        let size = (own.width, own.height);
        let Some(mut page) = Pages::new(&self.shm, &self.hand, size) else {
            return;
        };
        for (to, p) in page
            .bytes()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(&own.pixels)
        {
            *to = p.to_le_bytes();
        }
        let hot = (own.hot.0 as i32 / whole, own.hot.1 as i32 / whole);
        surface.set_buffer_scale(whole);
        surface.attach(Some(&page.buffer), 0, 0);
        surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
        surface.commit();
        pointer.set_cursor(self.serial.0, Some(&surface), hot.0, hot.1);
        self.glove = Some((surface, page, self.hot));
    }
    fn press(&mut self, code: u32) -> Option<i32> {
        Some(match code {
            1 => ESCAPE,
            15 if self.shift => 4,
            15 => 3,
            28 | 57 | 96 => 5,
            105 | 108 => 6,
            103 | 106 => 7,
            _ => return None,
        })
    }
    /// Keys that stay down count again and again.
    fn again(&mut self) {
        let (rate, wait) = self.repeat;
        let Some((key, since, done)) = &mut self.key else {
            return;
        };
        let along = since.elapsed().as_millis() as u32;
        if rate > 0 && along > wait && (along - wait) * rate / 1000 >= *done {
            *done += 1;
            if matches!(*key, 3 | 4 | 6 | 7) {
                self.inputs.push(Input::Key(*key));
            }
        }
    }
    /// The front window, as far as the desktop lists windows.
    pub fn front(&self) -> (bool, bool) {
        let Some(front) = self.windows.iter().find(|w| w.state.0) else {
            return (false, false);
        };
        let here = self.at().map(|s| &s.output);
        let on = front.outputs.is_empty() || here.is_some_and(|o| front.outputs.contains(o));
        (front.state.1 && on, super::x11::writes(&front.class))
    }
}

impl Veil {
    fn paint(&mut self, shm: &WlShm, hand: &Hand, scale: f32) {
        let units = (self.size.0 as f32 * scale, self.size.1 as f32 * scale);
        let size = (units.0.ceil() as u32, units.1.ceil() as u32);
        let Some(page) = self.sheet.page(shm, hand, size) else {
            return;
        };
        let (from, w, h) = &self.last;
        let (dx, dy) = (self.shift.0 as usize, self.shift.1 as usize);
        let row = size.0 as usize * 4;
        let bytes = page.bytes();
        bytes.fill(0);
        for y in 0..*h as usize {
            let source = &from[y * *w as usize * 4..][..*w as usize * 4];
            let at = (y + dy) * row + dx * 4;
            if let Some(to) = bytes.get_mut(at..at + source.len()) {
                swizzle(source, to);
            }
        }
        page.attach(&self.surface);
        if let Some(view) = &self.view {
            view.set_source(0., 0., units.0 as f64, units.1 as f64);
            view.set_destination(self.size.0, self.size.1);
        } else {
            self.surface.set_buffer_scale(scale.round().max(1.) as i32);
        }
        self.surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
        self.seen = true;
    }
    /// Shows a picture without anything on it.
    fn blank(&mut self, shm: &WlShm, hand: &Hand) {
        self.last.0.iter_mut().for_each(|v| *v = 0);
        if self.ready && self.last.1 > 0 {
            let scale = self.last.1 as f32 / self.size.0.max(1) as f32;
            self.paint(shm, hand, scale.max(1.));
            self.seen = false;
            self.surface.commit();
        }
    }
    fn end(self) {
        self.layer.destroy();
        self.view.iter().for_each(|v| v.destroy());
        self.surface.destroy();
    }
}
/// From red, green, blue and alpha to the other way around.
fn swizzle(from: &[u8], to: &mut [u8]) {
    for (f, t) in from
        .as_chunks::<4>()
        .0
        .iter()
        .zip(to.as_chunks_mut::<4>().0)
    {
        *t = [f[2], f[1], f[0], f[3]];
    }
}

impl Desk for Way {
    fn fds(&self) -> Vec<BorrowedFd<'_>> {
        let mut all = vec![self.conn.as_fd()];
        if let Some(eyes) = &self.eyes {
            all.extend(eyes.fds());
        }
        // Mice report up to 8000 times a second. While pictures come at every
        // refresh anyway, there is no need to wake up for each of them.
        if !self.fast {
            all.extend(self.mice.fds());
        }
        all
    }
    fn pump(&mut self, all: &mut Vec<Input>) -> Result<(), String> {
        let gone = |e: String| format!("The desktop is gone: {e}");
        if let Some(guard) = self.queue.prepare_read() {
            match guard.read() {
                Ok(_) => {}
                Err(wayland_client::backend::WaylandError::Io(e))
                    if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(gone(e.to_string())),
            }
        }
        self.queue
            .dispatch_pending(&mut self.state)
            .map_err(|e| gone(e.to_string()))?;
        if let Some(eyes) = &mut self.eyes {
            eyes.pump(all);
        }
        self.state.again();
        all.append(&mut self.state.inputs);
        self.mice.pump(all);
        if all.iter().any(|i| matches!(i, Input::Beat)) {
            self.fast = false;
        }
        Ok(())
    }
    fn flush(&mut self) {
        let _ = self.conn.flush();
    }
    fn look(&mut self) -> Option<Look> {
        self.fast = false;
        self.state.tidy();
        let eyes = self.eyes.as_mut()?;
        eyes.exact(self.mice.open());
        let mut look = eyes.look(&mut self.state)?;
        let mice = self.mice.look();
        look.buttons |= mice.buttons;
        look.held |= mice.held;
        look.nudged += mice.nudged;
        // Something was used, but no mouse: that was a key.
        if let Some(when) = self.state.stirred.take() {
            let moved = self
                .last
                .is_none_or(|l| (l.at.0, l.at.1) != (look.at.0, look.at.1));
            let used = moved || look.buttons != 0 || mice.used;
            if !used && self.mice.open() {
                self.keyed = Some(when);
            }
        }
        look.keyed |= self
            .keyed
            .is_some_and(|t| t.elapsed() < Duration::from_secs(1));
        look.over = self.state.panel.is_some() && (self.state.over || self.state.dragging);
        let on = self
            .state
            .screens
            .iter()
            .find(|s| s.holds(look.at.0, look.at.1));
        if let Some(on) = on {
            self.state.here = on.id;
        }
        self.last = Some(look);
        Some(look)
    }
    fn front(&mut self) -> (bool, bool) {
        let listed = self.state.front();
        let eyes = self.eyes.as_mut().map(|e| e.front()).unwrap_or_default();
        (listed.0 || eyes.0, listed.1 || eyes.1)
    }
    fn pet(&mut self, at: Pt, frame: &Frame, scale: f32) {
        let stage = self.eyes.as_mut().and_then(|e| e.stage());
        match (stage, &self.last) {
            (Some(stage), Some(look)) => stage.pet(at, frame, look),
            (Some(_), None) => {}
            _ => self.state.show(0, at, frame, scale),
        }
    }
    fn toy(&mut self, at: Pt, frame: &Frame, scale: f32) {
        let stage = self.eyes.as_mut().and_then(|e| e.stage());
        match (stage, &self.last) {
            (Some(stage), Some(look)) => stage.toy(at, frame, look),
            (Some(_), None) => {}
            _ => {
                let size = match (&self.state.veils[1], frame.rgba.is_null()) {
                    (Some(veil), true) => (veil.last.1, veil.last.2),
                    _ => (frame.width, frame.height),
                };
                let half = |v: u32| v as f32 / scale / 2.;
                let at = Pt(at.0 - half(size.0), at.1 - half(size.1));
                self.state.show(1, at, frame, scale);
            }
        }
    }
    fn hide_pet(&mut self) {
        match self.eyes.as_mut().and_then(|e| e.stage()) {
            Some(stage) => stage.hide_pet(),
            None => self.state.hide(0),
        }
    }
    fn hide_toy(&mut self) {
        match self.eyes.as_mut().and_then(|e| e.stage()) {
            Some(stage) => stage.hide_toy(),
            None => self.state.hide(1),
        }
        if std::mem::take(&mut self.hidden) {
            self.eyes.iter_mut().for_each(|e| e.show_arrow());
        }
    }
    fn rest(&mut self) {
        self.eyes.iter_mut().for_each(|e| e.rest());
    }
    fn hide_arrow(&mut self) -> bool {
        self.hidden = true;
        self.eyes.as_mut().is_some_and(|e| e.hide_arrow())
    }

    fn open(&mut self) {
        self.state.theme = self.eyes.as_ref().and_then(|e| e.theme());
        // Only a new window comes to the front everywhere.
        self.state.open();
    }
    fn close(&mut self) {
        self.state.close();
    }
    fn is_open(&self) -> bool {
        self.state.panel.is_some()
    }
    fn density(&self) -> f32 {
        self.state.density()
    }
    fn panel(&mut self, frame: &Frame, area: [i32; 4]) {
        let fit = self.state.fit();
        let state = &mut self.state;
        let Some(panel) = state.panel.as_mut().filter(|p| p.ready) else {
            return;
        };
        let (w, h) = (frame.width, frame.height);
        let size = (w as usize * h as usize) * 4;
        let all = unsafe { std::slice::from_raw_parts(frame.rgba, size) };
        panel.sheet.stale(area);
        let Some(page) = panel.sheet.page(&state.shm, &state.hand, (w, h)) else {
            return;
        };
        let part = page.take_stale();
        let [l, t, r, b] = part.map(|v| v.max(0) as usize);
        let (r, b) = (r.min(w as usize), b.min(h as usize));
        for y in t..b {
            let row = (y * w as usize + l) * 4..(y * w as usize + r) * 4;
            if l < r {
                swizzle(&all[row.clone()], &mut page.bytes()[row]);
            }
        }
        page.attach(&panel.surface);
        let (wide, high) = ((SIZE.0 * fit) as i32, (SIZE.1 * fit) as i32);
        match &panel.view {
            Some(view) => view.set_destination(wide, high),
            None => {
                let whole = (w as f32 / wide as f32).round().max(1.) as i32;
                panel.surface.set_buffer_scale(whole);
            }
        }
        let [l, t, r, b] = area;
        panel.surface.damage_buffer(l, t, r - l, b - t);
        panel.surface.commit();
        panel.drawn = true;
    }
    fn drag(&mut self) {
        self.state.held = Some(self.state.mouse);
    }
    fn hand(&mut self, on: bool) {
        self.state.hot = on;
        self.state.wear();
    }

    fn shortcut(&mut self, on: bool) -> bool {
        self.eyes.as_mut().is_some_and(|e| e.shortcut(on))
    }
    fn hz(&self) -> f32 {
        self.state.at().map_or(60., |s| s.hz)
    }
    fn beat(&mut self, skip: u32) -> bool {
        let done = self.eyes.as_mut().is_some_and(|e| e.beat(skip));
        let done = done || {
            let state = &mut self.state;
            let pet = state.veils[0].as_ref().filter(|v| v.seen);
            let panel = state.panel.as_ref().filter(|p| p.drawn);
            let surface = pet.map(|v| &v.surface).or(panel.map(|p| &p.surface));
            surface.is_some_and(|surface| {
                state.left = skip.max(1);
                surface.frame(&state.hand, ());
                surface.commit();
                true
            })
        };
        self.fast = done;
        done
    }
    fn note(&mut self) -> Option<Note> {
        self.needs()
    }
    fn allow(&mut self) {
        self.mice.allow();
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        hand: &Hand,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => {
                if interface == WlOutput::interface().name {
                    state.add_screen(registry, name, version);
                } else if interface == WlSeat::interface().name && state.seat.is_none() {
                    state.seat = Some(registry.bind(name, version.min(7), hand, ()));
                }
            }
            wl_registry::Event::GlobalRemove { name } => {
                for veil in &mut state.veils {
                    if veil.as_ref().is_some_and(|v| v.screen == name) {
                        veil.take().map(Veil::end);
                    }
                }
                if let Some(all) = &mut state.capture {
                    all.screens.retain(|e| e.screen != name);
                }
                state.screens.retain(|s| s.id != name);
            }
            _ => {}
        }
    }
}
impl Dispatch<WlOutput, u32> for State {
    fn event(
        state: &mut Self,
        output: &WlOutput,
        event: wl_output::Event,
        id: &u32,
        _: &Connection,
        _: &Hand,
    ) {
        let Some(screen) = state.screen(*id) else {
            return;
        };
        let mut done = output.version() < 2;
        match event {
            wl_output::Event::Geometry {
                x, y, transform, ..
            } => {
                if screen.extra.is_none() {
                    (screen.at[0], screen.at[1]) = (x, y);
                }
                use wl_output::Transform::*;
                screen.turned =
                    matches!(transform, WEnum::Value(_90 | _270 | Flipped90 | Flipped270));
            }
            wl_output::Event::Mode {
                flags: WEnum::Value(flags),
                width,
                height,
                refresh,
            } if flags.contains(wl_output::Mode::Current) => {
                screen.mode = [width, height];
                if refresh > 0 {
                    screen.hz = refresh as f32 / 1000.;
                }
            }
            wl_output::Event::Scale { factor } => screen.whole = factor.max(1),
            wl_output::Event::Name { name } => screen.name = name,
            wl_output::Event::Done => done = true,
            _ => {}
        }
        if done {
            screen.settle();
            state.watch(*id);
        }
    }
}
impl State {
    /// Follows the pointer on a display that is new.
    fn watch(&mut self, id: u32) {
        let (Some(capture), Some(pointer)) = (&mut self.capture, &self.pointer) else {
            return;
        };
        if let Some(screen) = self.screens.iter().find(|s| s.id == id) {
            capture.add(&self.hand, id, &screen.output, pointer);
        }
    }
    pub fn watch_all(&mut self) {
        let all: Vec<u32> = self.screens.iter().map(|s| s.id).collect();
        all.into_iter().for_each(|id| self.watch(id));
    }
}
impl Dispatch<ZxdgOutputV1, u32> for State {
    fn event(
        state: &mut Self,
        _: &ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        id: &u32,
        _: &Connection,
        _: &Hand,
    ) {
        let Some(screen) = state.screen(*id) else {
            return;
        };
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => {
                (screen.at[0], screen.at[1]) = (x, y);
            }
            zxdg_output_v1::Event::LogicalSize { width, height } => {
                (screen.at[2], screen.at[3]) = (width, height);
            }
            _ => {}
        }
    }
}
impl Dispatch<WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        hand: &Hand,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(all),
        } = event
        else {
            return;
        };
        if all.contains(wl_seat::Capability::Pointer) {
            if state.pointer.is_none() {
                let pointer = seat.get_pointer(hand, ());
                let shapes = state.shapes.as_ref();
                state.shape = shapes.map(|s| s.get_pointer(&pointer, hand, ()));
                state.pointer = Some(pointer);
                state.watch_all();
            }
        } else if let Some(pointer) = state.pointer.take() {
            if let Some(all) = &mut state.capture {
                all.screens.clear();
            }
            state.shape.take().iter().for_each(|s| s.destroy());
            pointer.release();
        }
        if all.contains(wl_seat::Capability::Keyboard) {
            if state.keyboard.is_none() {
                state.keyboard = Some(seat.get_keyboard(hand, ()));
            }
        } else if let Some(keyboard) = state.keyboard.take() {
            keyboard.release();
        }
    }
}
impl Dispatch<WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &Hand,
    ) {
        let points = |s: &Self, x: f64, y: f64| {
            let fit = s.fit();
            Pt(x as f32 / fit, y as f32 / fit)
        };
        match event {
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
            } => {
                if state.panel.as_ref().is_some_and(|p| p.surface == surface) {
                    state.serial.0 = serial;
                    (state.over, state.dragging) = (true, false);
                    state.mouse = points(state, surface_x, surface_y);
                    let m = state.mouse;
                    state.inputs.push(Input::Mouse(0, m.0, m.1));
                    state.wear();
                }
            }
            wl_pointer::Event::Leave { .. } => {
                (state.over, state.held) = (false, None);
                state.inputs.push(Input::Left);
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                let m = points(state, surface_x, surface_y);
                state.mouse = m;
                state.inputs.push(Input::Mouse(0, m.0, m.1));
                // A quick click must not move the panel.
                let far = |from: Pt| (from.0 - m.0).abs() + (from.1 - m.1).abs() > 3.;
                if state.held.is_some_and(far) {
                    state.held = None;
                    if let (Some(panel), Some(seat)) = (&state.panel, &state.seat) {
                        panel.window._move(seat, state.serial.1);
                        state.dragging = true;
                    }
                }
            }
            wl_pointer::Event::Button {
                serial,
                button: 0x110,
                state: WEnum::Value(now),
                ..
            } => {
                let down = now == wl_pointer::ButtonState::Pressed;
                if down {
                    state.serial.1 = serial;
                } else {
                    state.held = None;
                }
                let m = state.mouse;
                state
                    .inputs
                    .push(Input::Mouse(if down { 1 } else { 2 }, m.0, m.1));
            }
            _ => {}
        }
    }
}
impl Dispatch<WlKeyboard, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &Hand,
    ) {
        match event {
            wl_keyboard::Event::Enter { .. } => state.inputs.push(Input::Focus(true)),
            wl_keyboard::Event::Leave { .. } => {
                (state.shift, state.key) = (false, None);
                state.inputs.push(Input::Focus(false));
            }
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(now),
                ..
            } => {
                let down = now == wl_keyboard::KeyState::Pressed;
                if matches!(key, 42 | 54) {
                    state.shift = down;
                    return;
                }
                state.key = None;
                if let (true, Some(key)) = (down, state.press(key)) {
                    state.key = Some((key, Instant::now(), 0));
                    state.inputs.push(Input::Key(key));
                }
            }
            wl_keyboard::Event::RepeatInfo { rate, delay } => {
                state.repeat = (rate.max(0) as u32, delay.max(1) as u32);
            }
            _ => {}
        }
    }
}
impl Dispatch<WlCallback, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlCallback,
        event: wl_callback::Event,
        _: &(),
        _: &Connection,
        hand: &Hand,
    ) {
        let wl_callback::Event::Done { .. } = event else {
            return;
        };
        state.left = state.left.saturating_sub(1);
        if state.left == 0 {
            state.inputs.push(Input::Beat);
            return;
        }
        let pet = state.veils[0].as_ref().map(|v| &v.surface);
        if let Some(surface) = pet.or(state.panel.as_ref().map(|p| &p.surface)) {
            surface.frame(hand, ());
            surface.commit();
        }
    }
}
impl Dispatch<WpFractionalScaleV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &(),
        _: &Connection,
        _: &Hand,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            state.scale = Some(scale as f32 / 120.);
        }
    }
}
impl Dispatch<XdgWmBase, ()> for State {
    fn event(
        _: &mut Self,
        shell: &XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &Hand,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            shell.pong(serial);
        }
    }
}
impl Dispatch<XdgSurface, ()> for State {
    fn event(
        state: &mut Self,
        face: &XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &Hand,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            face.ack_configure(serial);
            if let Some(panel) = state.panel.as_mut().filter(|p| p.face == *face) {
                let first = !std::mem::replace(&mut panel.ready, true);
                if first {
                    state.inputs.push(Input::Stale);
                }
            }
        }
    }
}
impl Dispatch<XdgToplevel, ()> for State {
    fn event(
        state: &mut Self,
        window: &XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &Hand,
    ) {
        if let xdg_toplevel::Event::Close = event {
            if state.panel.as_ref().is_some_and(|p| p.window == *window) {
                state.inputs.push(Input::Close);
            }
        }
    }
}
impl Dispatch<ZwlrLayerSurfaceV1, usize> for State {
    fn event(
        state: &mut Self,
        layer: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        which: &usize,
        _: &Connection,
        _: &Hand,
    ) {
        let own = |v: &Option<Veil>| v.as_ref().is_some_and(|v| v.layer == *layer);
        match event {
            zwlr_layer_surface_v1::Event::Configure { serial, .. } => {
                layer.ack_configure(serial);
                if own(&state.veils[*which]) {
                    let veil = state.veils[*which].as_mut().unwrap();
                    veil.ready = true;
                }
            }
            zwlr_layer_surface_v1::Event::Closed if own(&state.veils[*which]) => {
                state.veils[*which].take().map(Veil::end);
            }
            _ => {}
        }
    }
}
impl Dispatch<ExtIdleNotificationV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        _: &(),
        _: &Connection,
        _: &Hand,
    ) {
        if let ext_idle_notification_v1::Event::Resumed = event {
            state.stirred = Some(Instant::now());
        }
    }
}
impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        event: zwlr_foreign_toplevel_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &Hand,
    ) {
        if let zwlr_foreign_toplevel_manager_v1::Event::Toplevel { toplevel } = event {
            state.windows.push(Window {
                handle: toplevel,
                class: String::new(),
                state: (false, false),
                outputs: vec![],
            });
        }
    }
    wayland_client::event_created_child!(State, ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}
impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        handle: &ZwlrForeignToplevelHandleV1,
        event: zwlr_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &Hand,
    ) {
        use zwlr_foreign_toplevel_handle_v1::Event::*;
        let Some(at) = state.windows.iter().position(|w| w.handle == *handle) else {
            return;
        };
        let window = &mut state.windows[at];
        match event {
            AppId { app_id } => window.class = app_id,
            OutputEnter { output } => window.outputs.push(output),
            OutputLeave { output } => window.outputs.retain(|o| *o != output),
            State { state: bits } => {
                let has = |v: u32| {
                    let all = bits.as_chunks::<4>().0.iter();
                    all.into_iter().any(|b| u32::from_ne_bytes(*b) == v)
                };
                window.state = (has(2), has(3));
            }
            Closed => {
                state.windows.remove(at);
                handle.destroy();
            }
            _ => {}
        }
    }
}
delegate_noop!(State: WlCompositor);
delegate_noop!(State: WlRegion);
delegate_noop!(State: WlShmPool);
delegate_noop!(State: WpViewporter);
delegate_noop!(State: WpViewport);
delegate_noop!(State: WpFractionalScaleManagerV1);
delegate_noop!(State: WpCursorShapeManagerV1);
delegate_noop!(State: WpCursorShapeDeviceV1);
delegate_noop!(State: ZxdgDecorationManagerV1);
delegate_noop!(State: ZxdgOutputManagerV1);
delegate_noop!(State: ZwlrLayerShellV1);
delegate_noop!(State: ExtIdleNotifierV1);
delegate_noop!(State: ignore WlShm);
delegate_noop!(State: ignore WlSurface);
delegate_noop!(State: ignore ZxdgToplevelDecorationV1);
