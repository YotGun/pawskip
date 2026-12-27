use crate::{
    model::*,
    pet,
    toys::{self, Motion, Pose},
    ui::{self, Item, Ui},
    watch::Watch,
};
use std::{cell::RefCell, ptr, time::Instant};
use tiny_skia::Pixmap;

struct App {
    settings: Settings,
    paused: bool,
    ui: Ui,
    chase: Chase,
    started: Instant,
    pet_time: f32,
    pet: Option<Pixmap>,
    nap: pet::Nap,
    toy: Option<((usize, u32, Pose), Pixmap)>,
    motion: Motion,
    watch: Watch,
    prev_scale: f32,
    screen: Pt,
    redraw_pet: bool,
    last_mouse: Option<(f32, f32)>,
    last_look: i32,
    /// The pointer and the pet have calmed down.
    easy: bool,
    /// When the pet was last drawn, not just moved.
    drawn: f32,
    /// 1 on battery and 2 when the system saves energy.
    saver: u8,
}
impl App {
    fn new(settings: Settings) -> Self {
        Self {
            settings,
            paused: false,
            ui: Ui::default(),
            chase: Chase::default(),
            started: Instant::now(),
            pet_time: -1.,
            pet: None,
            nap: None,
            toy: None,
            motion: Motion::default(),
            watch: Watch::default(),
            prev_scale: 0.,
            screen: Pt::default(),
            redraw_pet: true,
            last_mouse: None,
            last_look: 0,
            easy: false,
            drawn: 0.,
            saver: 0,
        }
    }
    fn now(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }
    fn activate(&mut self, item: Item, keyboard: bool) -> i32 {
        match item {
            Item::Close => return if self.settings.quit { 3 } else { 2 },
            Item::Drag => return 1,
            Item::Pause => {
                self.paused = !self.paused;
                self.chase = Chase::default();
            }
            Item::Collar => self.settings.collar = !self.settings.collar,
            Item::Pet(i) => self.settings.pet = i,
            Item::Hat(i) => self.settings.hat = i,
            Item::Toy(i) => self.settings.toy = i,
            Item::Closing(i) => self.settings.quit = i == 1,
            Item::Moves(i) => self.settings.chase = i == 1,
            Item::Preview => {
                self.ui.tap = true;
                self.ui.pressed = !keyboard;
                return 0;
            }
            Item::Size if !keyboard => {
                self.ui.sliding = true;
                self.settings.size = ui::size_at(self.ui.mouse.0);
            }
            // The system owns this setting. It reports back with command 18.
            Item::Startup => return if self.ui.startup { 5 } else { 4 },
            Item::Yes | Item::Later => {
                self.settings.asked = true;
                self.ui.focus = Item::Blank;
                self.ui.hover = Item::Blank;
                self.ui.dirty = true;
                return if item == Item::Yes { 4 } else { 0 };
            }
            _ => {}
        }
        self.ui.dirty = true;
        0
    }
    fn input(&mut self, kind: i32, m: Pt) -> i32 {
        let prev = self.settings;
        let mut action = 0;
        match kind {
            0..=2 => {
                let hover = ui::hit(m, !self.settings.asked);
                self.ui.dirty |= self.ui.hover != hover;
                self.ui.hover = hover;
                // Any movement over the panel wakes its playground.
                let inside = (0. ..ui::W).contains(&m.0) && (0. ..ui::H).contains(&m.1);
                self.ui.touched |= inside && (m.0, m.1) != (self.ui.mouse.0, self.ui.mouse.1);
                self.ui.mouse = m;
                if kind == 1 {
                    self.ui.focus = Item::Blank;
                    action = self.activate(hover, false);
                }
                if kind == 2 {
                    self.ui.pressed = false;
                }
                if self.ui.sliding {
                    self.settings.size = ui::size_at(m.0);
                    if kind == 2 {
                        self.ui.sliding = false;
                        self.settings.save();
                    }
                }
            }
            3 => self.ui.next(false, !self.settings.asked),
            4 => self.ui.next(true, !self.settings.asked),
            5 => action = self.activate(self.ui.focus, true),
            6 | 7 => {
                let d = if kind == 6 { -1 } else { 1 };
                let shift = |i: usize, n: usize| (i as i32 + d).rem_euclid(n as i32) as usize;
                self.ui.focus = match self.ui.focus {
                    Item::Pet(i) => Item::Pet(shift(i, PETS.len())),
                    Item::Hat(i) => Item::Hat(shift(i, HATS.len())),
                    Item::Toy(i) => Item::Toy(shift(i, TOYS.len())),
                    Item::Closing(i) => Item::Closing(shift(i, CLOSING.len())),
                    Item::Moves(i) => Item::Moves(shift(i, MOVES.len())),
                    Item::Size => {
                        self.settings.size = (self.settings.size as i32 + d * 2)
                            .clamp(Settings::MIN as _, Settings::MAX as _)
                            as u8;
                        Item::Size
                    }
                    item => item,
                };
                if matches!(
                    self.ui.focus,
                    Item::Pet(_) | Item::Hat(_) | Item::Toy(_) | Item::Closing(_) | Item::Moves(_)
                ) {
                    self.activate(self.ui.focus, true);
                }
            }
            8 => action = self.activate(Item::Pause, true),
            9 => {
                self.ui.dirty = true;
                self.ui.focus = Item::Blank;
            }
            10 => return self.paused as i32,
            11 => return self.settings.toy as i32,
            // The overlay was hidden. The pet stays where it is, so it never
            // jumps when it comes back.
            12 => self.redraw_pet = true,
            13 => {
                // Closing the panel releases its full resolution buffers while
                // the small desktop overlay keeps running.
                let startup = self.ui.startup;
                self.ui = Ui::default();
                self.ui.startup = startup;
            }
            14 => return (self.chase.squash() * 100.).round() as i32,
            // One is asleep and two is so deep that nothing moves.
            15 => return self.chase.asleep() as i32 + self.chase.deep() as i32,
            // Command W and Alt F4 follow the X.
            16 => action = self.activate(Item::Close, true),
            17 => {
                self.chase.cross();
                self.redraw_pet = true;
            }
            18 => {
                self.ui.dirty |= self.ui.startup != (m.0 > 0.);
                self.ui.startup = m.0 > 0.;
            }
            19 => self.chase.scroll(m.1),
            20 => self.chase.meow(),
            21 => return self.ui.asleep() as i32 + self.ui.deep() as i32,
            22 => self.saver = m.0 as u8,
            // The most frames per second worth drawing now. Zero means every
            // refresh of the display.
            23 => {
                return match self.saver {
                    0 if self.easy && self.ui.hover != Item::Preview => 60,
                    0 => 0,
                    1 => 60,
                    _ => 30,
                }
            }
            _ => {}
        }
        if prev != self.settings {
            if !self.ui.sliding {
                self.settings.save();
            }
            self.ui.dirty = true;
            self.redraw_pet = true;
        }
        action
    }
    fn companion(&mut self, mouse: Pt, screen: Pt, scale: f32, buttons: u8, look: i32) -> Frame {
        let (down, precision) = (buttons != 0, look & 1 != 0);
        let now = self.now();
        let dt = now - self.pet_time;
        let crossed = self.chase.crossing();
        if self.screen.0 != screen.0 || self.screen.1 != screen.1 || self.prev_scale != scale {
            self.screen = screen;
            self.prev_scale = scale;
            self.redraw_pet = true;
            self.chase.cross();
        }
        // Every refresh of the display gets its own drawing. A sitting pet
        // moves too slowly to need more than 60, and a sleeping one, where
        // just the letters drift, needs even less.
        let still = self.last_mouse == Some((mouse.0, mouse.1));
        let pace = match still && !down {
            true if self.chase.asleep() => 0.03,
            true if self.chase.calm() => 0.0125,
            _ => 0.003,
        };
        let same = still && !down && look == self.last_look;
        if !self.redraw_pet && (dt < pace || same && self.chase.deep()) {
            return Frame::skip();
        }
        self.last_look = look;
        let from = self.last_mouse.map_or(mouse, |v| Pt(v.0, v.1));
        self.last_mouse = Some((mouse.0, mouse.1));
        self.pet_time = now;
        let changed = std::mem::take(&mut self.redraw_pet);
        let sz = self.settings.size as f32;
        self.chase.top = self.settings.top();
        self.chase.toy = self.settings.toy != 5;
        self.chase.buttons = buttons;
        self.chase.load = look & 2 != 0;
        let push = self.chase.push();
        self.chase.step(dt, mouse, screen, sz, down, precision);
        let shift = if crossed { Pt::default() } else { mouse - from };
        let shift = shift + (self.chase.push() - push);
        self.easy = same && self.chase.calm();
        self.motion.step(
            self.settings.toy,
            dt.clamp(0.001, 0.1),
            shift,
            !self.chase.asleep(),
        );
        let unit = sz * scale / 100.;
        // Whole pixel steps keep the drawing crisp while it glides.
        let (dim, foot) = pet::frame(unit);
        let at = self.chase.pos - Pt(foot.0 / scale, foot.1 / scale);
        // Very fast displays move the pet on every refresh but redraw it on
        // every other one, because nearly all of the work is in the drawing.
        if !changed && now - self.drawn < 0.0047 {
            return Frame {
                rgba: ptr::null(),
                width: dim.0,
                height: dim.1,
                x: at.0,
                y: at.1,
            };
        }
        self.drawn = now;
        let (page, foot) = pet::sprite(&mut self.pet, unit);
        let act = &self.chase.act;
        if changed || !self.chase.asleep() {
            self.nap = None;
        }
        if self.chase.asleep() {
            pet::napping(page, self.settings, act, foot, unit, &mut self.nap, now);
        } else {
            pet::pet(page, self.settings, act, foot, unit);
        }
        Frame::from(page, at)
    }
}

thread_local! {static APP:RefCell<App>=RefCell::new(App::new(Settings::load()));}

// A frame is borrowed until the next call to the same renderer on the UI thread.
// Both platforms copy pixels into their native window backing store.
#[repr(C)]
pub struct Frame {
    pub rgba: *const u8,
    pub width: u32,
    pub height: u32,
    pub x: f32,
    pub y: f32,
}
impl Frame {
    fn skip() -> Self {
        Self {
            rgba: ptr::null(),
            width: 0,
            height: 0,
            x: 0.,
            y: 0.,
        }
    }
    fn from(p: &Pixmap, origin: Pt) -> Self {
        Self {
            rgba: p.data().as_ptr(),
            width: p.width(),
            height: p.height(),
            x: origin.0,
            y: origin.1,
        }
    }
}
#[no_mangle]
pub extern "C" fn paw_input(kind: i32, x: f32, y: f32) -> i32 {
    APP.with_borrow_mut(|a| a.input(kind, Pt(x, y)))
}
/// Whether the pet may be on screen. The flags are explained in `watch`.
#[no_mangle]
pub extern "C" fn paw_watch(now: u32, flags: u32) -> u32 {
    APP.with_borrow_mut(|a| a.watch.look(now, flags))
}
/// The panel without its playground. Empty unless something changed.
#[cfg(not(windows))]
#[no_mangle]
pub extern "C" fn paw_panel(scale: f32, force: bool) -> Frame {
    APP.with_borrow_mut(|a| {
        a.ui.dirty |= force;
        let (settings, paused) = (a.settings, a.paused);
        a.ui.base(settings, paused, scale)
            .map_or(Frame::skip(), |p| Frame::from(p, Pt::default()))
    })
}
/// The playground pet, placed in panel pixels. Empty until a frame is due.
#[cfg(not(windows))]
#[no_mangle]
pub extern "C" fn paw_play(scale: f32) -> Frame {
    APP.with_borrow_mut(|a| {
        let now = a.now();
        a.ui.play(a.settings, a.paused, now, scale)
            .map_or(Frame::skip(), |(p, at)| {
                Frame::from(p, Pt(at.0 as f32, at.1 as f32))
            })
    })
}
/// The playground toy. The position is always set, but there are only pixels
/// when the picture changed.
#[cfg(not(windows))]
#[no_mangle]
pub extern "C" fn paw_ball(scale: f32) -> Frame {
    APP.with_borrow_mut(|a| {
        let (p, at) = a.ui.toy(a.settings, scale);
        let at = Pt(at.0 as f32, at.1 as f32);
        p.map_or(
            Frame {
                x: at.0,
                y: at.1,
                ..Frame::skip()
            },
            |p| Frame::from(p, at),
        )
    })
}
/// The whole panel as one picture, with the area that changed as left, top,
/// right and bottom pixels.
#[cfg(windows)]
pub fn panel_page(scale: f32, force: bool) -> Option<(Frame, [i32; 4])> {
    APP.with_borrow_mut(|a| {
        a.ui.dirty |= force;
        let now = a.now();
        let (page, area) = a.ui.compose(a.settings, a.paused, now, scale)?;
        Some((Frame::from(page, Pt::default()), area))
    })
}
/// `buttons` has a bit for the left, right and middle one. `look` is 1 where
/// the pet must keep clear of the pointer and 2 while the system is busy.
#[no_mangle]
pub extern "C" fn paw_pet(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    scale: f32,
    buttons: u8,
    look: i32,
) -> Frame {
    APP.with_borrow_mut(|a| a.companion(Pt(x, y), Pt(w, h), scale, buttons, look))
}
/// The toy as it looks right now. The position is how far the pet has rolled
/// it from the click point, and there are only pixels when it changed.
#[cfg(not(windows))]
#[no_mangle]
pub extern "C" fn paw_toy(scale: f32, force: bool) -> Frame {
    APP.with_borrow_mut(|a| {
        let kind = a.settings.toy;
        let look = (kind, scale.to_bits(), a.motion.pose(kind, a.chase.squash()));
        let at = a.chase.push();
        if !force && a.toy.as_ref().is_some_and(|t| t.0 == look) {
            return Frame {
                x: at.0,
                y: at.1,
                ..Frame::skip()
            };
        }
        a.toy = Some((look, toy_page(scale, kind, look.2)));
        Frame::from(&a.toy.as_ref().unwrap().1, at)
    })
}
/// The look of the toy and its distance from the click point.
#[cfg(windows)]
pub fn toy_pose() -> (Pose, Pt) {
    APP.with_borrow(|a| {
        (
            a.motion.pose(a.settings.toy, a.chase.squash()),
            a.chase.push(),
        )
    })
}
/// Draws one toy without the running app.
#[cfg(windows)]
pub fn toy_frame(scale: f32, kind: usize, pose: Pose) -> Frame {
    APP.with_borrow_mut(|a| {
        a.toy = Some(((kind, 0, pose), toy_page(scale, kind, pose)));
        Frame::from(&a.toy.as_ref().unwrap().1, Pt::default())
    })
}
fn toy_page(scale: f32, kind: usize, pose: Pose) -> Pixmap {
    let dim = (scale * 32.).round() as u32;
    let mut pix = Pixmap::new(dim, dim).unwrap();
    toys::sticker(&mut pix, scale, kind, pose);
    pix
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_collar_and_hats() {
        let mut a = App::new(Settings::default());
        for i in 0..HATS.len() {
            a.activate(Item::Hat(i), false);
            assert_eq!(a.settings.hat, i);
            assert!(a.settings.collar);
        }
        a.activate(Item::Collar, false);
        a.activate(Item::Hat(0), false);
        assert!(!a.settings.collar);
        assert_eq!(a.settings.hat, 0);
    }
    #[test]
    fn pause_and_close_keep_wardrobe_settings() {
        let mut a = App::new(Settings {
            hat: 3,
            toy: 1,
            asked: true,
            ..Settings::default()
        });
        let settings = a.settings;
        a.input(1, Pt(340., 35.));
        assert!(a.paused);
        assert_eq!(a.input(1, Pt(440., 35.)), 2);
        a.input(13, Pt::default());
        a.input(8, Pt::default());
        assert!(!a.paused);
        assert_eq!(a.settings, settings);
    }

    #[test]
    fn it_asks_once_about_startup() {
        let mut a = App::new(Settings::default());
        assert_eq!(a.input(1, Pt(100., 345.)), 0);
        assert!(a.settings.pet == 0 && !a.settings.asked);
        assert_eq!(a.activate(Item::Yes, false), 4);
        assert!(a.settings.asked);
        // From now on it is a switch that shows what the system says.
        a.input(18, Pt(1., 0.));
        assert_eq!(a.activate(Item::Startup, false), 5);
        a.input(18, Pt(0., 0.));
        assert_eq!(a.activate(Item::Startup, false), 4);
        a.input(13, Pt::default());
        assert!(!a.ui.startup);
    }

    #[test]
    fn the_x_hides_unless_told_to_quit() {
        let mut a = App::new(Settings::default());
        let x = Pt(440., 35.);
        assert_eq!((a.input(1, x), a.input(16, x)), (2, 2));
        a.activate(Item::Closing(1), false);
        assert_eq!((a.input(1, x), a.input(16, x)), (3, 3));
        a.activate(Item::Closing(0), false);
        assert_eq!(a.input(1, x), 2);
    }

    #[test]
    fn pointer_frames_have_a_visible_hotspot() {
        for n in 0..5 {
            let f = toy_page(2., n, Pose::default());
            let pix = f.data();
            assert!(pix[(32 * 64 + 32) * 4 + 3] > 200);
        }
    }
}
