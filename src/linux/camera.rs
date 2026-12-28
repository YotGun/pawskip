//! Pictures of a small part of the screen for `shape`. They come over a
//! connection of their own, so that nothing else waits for them.
use super::shape::{Camera, Shot, REACH};
use rustix::{
    fd::AsFd,
    fs::{ftruncate, memfd_create, MemfdFlags},
};
use std::{
    collections::HashMap,
    fs::File,
    os::unix::fs::FileExt,
    sync::{Arc, Mutex},
};
use wayland_client::{
    delegate_noop,
    globals::{registry_queue_init, GlobalListContents},
    protocol::{
        wl_buffer::WlBuffer,
        wl_output::{self, WlOutput},
        wl_registry::{self, WlRegistry},
        wl_shm::{Format, WlShm},
        wl_shm_pool::WlShmPool,
    },
    Connection, Dispatch, EventQueue, QueueHandle, WEnum,
};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{self as frame, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
};

/// A display in the units of the desktop.
#[derive(Clone, PartialEq)]
pub struct Place {
    pub name: String,
    pub at: [f32; 4],
    /// Pixels per unit.
    pub scale: f32,
}
pub type Places = Arc<Mutex<Vec<Place>>>;

#[derive(Default)]
struct Roll {
    /// Displays by name.
    screens: HashMap<String, WlOutput>,
    page: Option<(Format, u32, u32, u32)>,
    flipped: bool,
    done: Option<bool>,
}
struct Studio {
    line: EventQueue<Roll>,
    shm: WlShm,
    copies: ZwlrScreencopyManagerV1,
    roll: Roll,
    places: Places,
}
type Trouble = Box<dyn std::error::Error>;

impl Studio {
    fn open(places: Places) -> Result<Self, Trouble> {
        let connection = Connection::connect_to_env()?;
        let (globals, mut line) = registry_queue_init::<Roll>(&connection)?;
        let hand = line.handle();
        let shm = globals.bind(&hand, 1..=1, ())?;
        let copies = globals.bind(&hand, 1..=3, ())?;
        for one in globals.contents().clone_list() {
            if one.interface == "wl_output" && one.version >= 4 {
                let _: WlOutput = globals.registry().bind(one.name, 4, &hand, ());
            }
        }
        let mut roll = Roll::default();
        line.roundtrip(&mut roll)?;
        Ok(Self {
            line,
            shm,
            copies,
            roll,
            places,
        })
    }
    fn shoot(&mut self, at: (f32, f32), pointer: bool) -> Result<Shot, Trouble> {
        let hand = self.line.handle();
        let places = self.places.lock().unwrap().clone();
        let inside = |p: &&Place| {
            let (x, y) = (at.0 - p.at[0], at.1 - p.at[1]);
            x >= 0. && y >= 0. && x < p.at[2] && y < p.at[3]
        };
        let place = places.iter().find(inside).ok_or("no display there")?;
        let (x, y) = (at.0 - place.at[0], at.1 - place.at[1]);
        let (name, size, scale) = (&place.name, (place.at[2], place.at[3]), place.scale);
        let output = self.roll.screens.get(name).ok_or("an unknown display")?;
        let from = |v: f32| (v - REACH).floor().max(0.);
        let to = |v: f32, all: f32| (v + REACH).floor().min(all.floor());
        let (left, top) = (from(x), from(y));
        let (wide, high) = (to(x, size.0) - left, to(y, size.1) - top);
        let frame = self.copies.capture_output_region(
            pointer as i32,
            output,
            left as i32,
            top as i32,
            wide as i32,
            high as i32,
            &hand,
            (),
        );
        (self.roll.page, self.roll.done, self.roll.flipped) = (None, None, false);
        self.line.roundtrip(&mut self.roll)?;
        let Some((format, w, h, stride)) = self.roll.page else {
            frame.destroy();
            return Err("no size".into());
        };
        // The order of the bytes in memory.
        let order = match format {
            Format::Argb8888 | Format::Xrgb8888 => [2, 1, 0],
            Format::Abgr8888 | Format::Xbgr8888 => [0, 1, 2],
            _ => return Err(format!("unknown colors {format:?}").into()),
        };
        if w > 2048 || h > 2048 || stride < w * 4 || stride > 1 << 16 {
            return Err("a strange size".into());
        }
        let length = stride as u64 * h as u64;
        let file = memfd_create("pawskip", MemfdFlags::CLOEXEC)?;
        ftruncate(&file, length)?;
        let pool = self.shm.create_pool(file.as_fd(), length as i32, &hand, ());
        let (iw, ih) = (w as i32, h as i32);
        let buffer = pool.create_buffer(0, iw, ih, stride as i32, format, &hand, ());
        pool.destroy();
        frame.copy(&buffer);
        while self.roll.done.is_none() {
            self.line.blocking_dispatch(&mut self.roll)?;
        }
        frame.destroy();
        buffer.destroy();
        self.line.flush()?;
        if self.roll.done == Some(false) {
            return Err("refused".into());
        }
        let mut data = vec![0; length as usize];
        File::from(file).read_exact_at(&mut data, 0)?;
        let mut rows: Vec<&[u8]> = data.chunks_exact(stride as usize).collect();
        if self.roll.flipped {
            rows.reverse();
        }
        let each = rows
            .iter()
            .flat_map(|r| r[..w as usize * 4].as_chunks::<4>().0);
        Ok(Shot {
            wide: w as usize,
            pixels: each.map(|p| order.map(|i: usize| p[i])).collect(),
            at: ((x - left) * scale, (y - top) * scale),
        })
    }
}
pub fn camera(places: Places) -> Camera {
    let mut studio: Option<Studio> = None;
    Box::new(move |at, _, pointer| {
        let mut take = || {
            if studio.is_none() {
                studio = Some(Studio::open(places.clone())?);
            }
            studio.as_mut().unwrap().shoot(at, pointer)
        };
        let shot = take().map_err(|e: Trouble| e.to_string());
        if shot.is_err() {
            // A display may be new, for example.
            studio = None;
        }
        shot
    })
}

impl Dispatch<WlRegistry, GlobalListContents> for Roll {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<WlOutput, ()> for Roll {
    fn event(
        roll: &mut Self,
        output: &WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = event {
            roll.screens.insert(name, output.clone());
        }
    }
}
impl Dispatch<ZwlrScreencopyFrameV1, ()> for Roll {
    fn event(
        roll: &mut Self,
        _: &ZwlrScreencopyFrameV1,
        event: frame::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            frame::Event::Buffer {
                format: WEnum::Value(format),
                width,
                height,
                stride,
            } => roll.page = Some((format, width, height, stride)),
            frame::Event::Flags {
                flags: WEnum::Value(flags),
            } => roll.flipped = flags.contains(frame::Flags::YInvert),
            frame::Event::Ready { .. } => roll.done = Some(true),
            frame::Event::Failed => roll.done = Some(false),
            _ => {}
        }
    }
}
delegate_noop!(Roll: ignore WlShm);
delegate_noop!(Roll: ignore WlBuffer);
delegate_noop!(Roll: WlShmPool);
delegate_noop!(Roll: ZwlrScreencopyManagerV1);
