//! Pictures in memory that this program and the desktop both see.
use super::wayland::{Hand, State};
use rustix::{
    fd::AsFd,
    fs::{ftruncate, memfd_create, MemfdFlags},
    mm::{mmap, munmap, MapFlags, ProtFlags},
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use wayland_client::{
    protocol::{
        wl_buffer::{self, WlBuffer},
        wl_shm::{Format, WlShm},
        wl_surface::WlSurface,
    },
    Connection, Dispatch,
};

pub struct Pages {
    pub buffer: WlBuffer,
    pub size: (u32, u32),
    at: *mut u8,
    length: usize,
    /// The desktop may still read it.
    busy: Arc<AtomicBool>,
    /// What changed since this page was last drawn.
    stale: [i32; 4],
}
impl Pages {
    pub fn new(shm: &WlShm, hand: &Hand, size: (u32, u32)) -> Option<Self> {
        Self::with(shm, hand, size, Format::Argb8888)
    }
    pub fn with(shm: &WlShm, hand: &Hand, size: (u32, u32), format: Format) -> Option<Self> {
        let length = size.0 as usize * size.1 as usize * 4;
        if length == 0 || length > 1 << 30 {
            return None;
        }
        let file = memfd_create("pawskip", MemfdFlags::CLOEXEC).ok()?;
        ftruncate(&file, length as u64).ok()?;
        let at = unsafe {
            mmap(
                std::ptr::null_mut(),
                length,
                ProtFlags::READ | ProtFlags::WRITE,
                MapFlags::SHARED,
                &file,
                0,
            )
        };
        let at = at.ok()? as *mut u8;
        let pool = shm.create_pool(file.as_fd(), length as i32, hand, ());
        let busy = Arc::new(AtomicBool::new(false));
        let (w, h) = (size.0 as i32, size.1 as i32);
        let buffer = pool.create_buffer(0, w, h, w * 4, format, hand, busy.clone());
        pool.destroy();
        Some(Self {
            buffer,
            size,
            at,
            length,
            busy,
            stale: [0, 0, w, h],
        })
    }
    pub fn bytes(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.at, self.length) }
    }
    pub fn attach(&self, surface: &WlSurface) {
        self.busy.store(true, Ordering::Relaxed);
        surface.attach(Some(&self.buffer), 0, 0);
    }
    pub fn take_stale(&mut self) -> [i32; 4] {
        std::mem::replace(&mut self.stale, NOTHING)
    }
}
impl Drop for Pages {
    fn drop(&mut self) {
        self.buffer.destroy();
        let _ = unsafe { munmap(self.at as _, self.length) };
    }
}
impl Dispatch<WlBuffer, Arc<AtomicBool>> for State {
    fn event(
        _: &mut Self,
        _: &WlBuffer,
        event: wl_buffer::Event,
        busy: &Arc<AtomicBool>,
        _: &Connection,
        _: &Hand,
    ) {
        if let wl_buffer::Event::Release = event {
            busy.store(false, Ordering::Relaxed);
        }
    }
}

const NOTHING: [i32; 4] = [i32::MAX, i32::MAX, 0, 0];
/// As many pages as the desktop holds on to, and one more.
#[derive(Default)]
pub struct Sheet {
    pages: Vec<Pages>,
}
impl Sheet {
    /// A page of this size that nobody reads.
    pub fn page(&mut self, shm: &WlShm, hand: &Hand, size: (u32, u32)) -> Option<&mut Pages> {
        self.pages.retain(|p| p.size == size);
        let free = |p: &Pages| !p.busy.load(Ordering::Relaxed);
        let at = match self.pages.iter().position(free) {
            Some(at) => at,
            None if self.pages.len() > 5 => return None,
            None => {
                self.pages.push(Pages::new(shm, hand, size)?);
                self.pages.len() - 1
            }
        };
        self.pages.get_mut(at)
    }
    /// This area of every page has to be drawn again.
    pub fn stale(&mut self, area: [i32; 4]) {
        for page in &mut self.pages {
            let old = page.stale;
            page.stale = [
                old[0].min(area[0]),
                old[1].min(area[1]),
                old[2].max(area[2]),
                old[3].max(area[3]),
            ];
        }
    }
}
