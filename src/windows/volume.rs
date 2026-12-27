//! Follows the main volume wherever it is changed: with keys, a headset, the
//! taskbar or another program.
use std::{
    cell::Cell,
    ffi::c_void,
    ptr::null_mut,
    sync::atomic::{AtomicIsize, Ordering::Relaxed},
};
use windows_sys::{
    core::{GUID, HRESULT},
    Win32::{Foundation::*, System::Com::*, UI::WindowsAndMessaging::*},
};

/// Posted with the mute state and the bits of the volume.
pub const CHANGED: u32 = WM_APP + 15;
/// Posted when another device plays the sound from now on.
pub const MOVED: u32 = WM_APP + 16;

const ENUMERATOR: GUID = GUID::from_u128(0xbcde0395_e52f_467c_8e3d_c4579291692e);
const IID_IUNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_c000_000000000046);
const IID_ENUMERATOR: GUID = GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6);
const IID_VOLUME: GUID = GUID::from_u128(0x5cdf2c82_841e_4546_9722_0cf74078229a);
const IID_VOLUME_CALLBACK: GUID = GUID::from_u128(0x657804fa_d6ad_4496_8a60_352752af4f89);
const IID_DEVICE_CALLBACK: GUID = GUID::from_u128(0x7991eec9_7e89_4d85_8390_6c703cec60c0);

type This = *mut c_void;
type Query = unsafe extern "system" fn(This, *const GUID, *mut This) -> HRESULT;
type Count = unsafe extern "system" fn(This) -> u32;
/// What Windows calls when the volume changes.
#[repr(C)]
struct VolumeTable {
    query: Query,
    add: Count,
    release: Count,
    notify: unsafe extern "system" fn(This, *const Notice) -> HRESULT,
}
#[repr(C)]
struct Notice {
    context: GUID,
    muted: i32,
    level: f32,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Key {
    set: GUID,
    id: u32,
}
/// What Windows calls when headphones come and go.
#[repr(C)]
struct DeviceTable {
    query: Query,
    add: Count,
    release: Count,
    state: unsafe extern "system" fn(This, *const u16, u32) -> HRESULT,
    added: unsafe extern "system" fn(This, *const u16) -> HRESULT,
    removed: unsafe extern "system" fn(This, *const u16) -> HRESULT,
    default: unsafe extern "system" fn(This, i32, i32, *const u16) -> HRESULT,
    property: unsafe extern "system" fn(This, *const u16, Key) -> HRESULT,
}
#[repr(C)]
struct Listener<T: 'static>(&'static T);
static VOLUME: Listener<VolumeTable> = Listener(&VolumeTable {
    query: query_volume,
    add: one,
    release: one,
    notify,
});
static DEVICES: Listener<DeviceTable> = Listener(&DeviceTable {
    query: query_devices,
    add: one,
    release: one,
    state: device_state,
    added: device,
    removed: device,
    default: device_default,
    property: device_property,
});
/// Windows calls from its own threads, so everything goes to the main window.
static MAIN: AtomicIsize = AtomicIsize::new(0);

unsafe fn answer(this: This, id: *const GUID, out: *mut This, own: GUID) -> HRESULT {
    if id.is_null() || out.is_null() {
        return E_POINTER;
    }
    let bits = |g: &GUID| (g.data1, g.data2, g.data3, g.data4);
    let known = bits(&*id) == bits(&own) || bits(&*id) == bits(&IID_IUNKNOWN);
    *out = if known { this } else { null_mut() };
    if known {
        S_OK
    } else {
        E_NOINTERFACE
    }
}
unsafe extern "system" fn query_volume(this: This, id: *const GUID, out: *mut This) -> HRESULT {
    answer(this, id, out, IID_VOLUME_CALLBACK)
}
unsafe extern "system" fn query_devices(this: This, id: *const GUID, out: *mut This) -> HRESULT {
    answer(this, id, out, IID_DEVICE_CALLBACK)
}
unsafe extern "system" fn one(_: This) -> u32 {
    1
}
unsafe fn post(message: u32, w: WPARAM, l: LPARAM) -> HRESULT {
    PostMessageW(MAIN.load(Relaxed) as HWND, message, w, l);
    S_OK
}
unsafe extern "system" fn notify(_: This, notice: *const Notice) -> HRESULT {
    if notice.is_null() {
        return E_POINTER;
    }
    let n = &*notice;
    post(
        CHANGED,
        (n.muted != 0) as WPARAM,
        n.level.to_bits() as LPARAM,
    )
}
unsafe extern "system" fn device_state(_: This, _: *const u16, _: u32) -> HRESULT {
    S_OK
}
unsafe extern "system" fn device(_: This, _: *const u16) -> HRESULT {
    S_OK
}
unsafe extern "system" fn device_default(_: This, flow: i32, role: i32, _: *const u16) -> HRESULT {
    // Playing, for everything but calls.
    if (flow, role) == (0, 0) {
        post(MOVED, 0, 0);
    }
    S_OK
}
unsafe extern "system" fn device_property(_: This, _: *const u16, _: Key) -> HRESULT {
    S_OK
}

/// Function `index` of a COM object.
unsafe fn method(object: This, index: usize) -> *const c_void {
    *(*(object as *const *const *const c_void)).add(index)
}
macro_rules! call {
    ($object:expr, $index:expr, ($($kind:ty),*), $($arg:expr),*) => {{
        let f: unsafe extern "system" fn(This, $($kind),*) -> HRESULT =
            std::mem::transmute(method($object, $index));
        f($object, $($arg),*)
    }};
}
unsafe fn release(object: This) {
    if !object.is_null() {
        let f: Count = std::mem::transmute(method(object, 2));
        f(object);
    }
}

thread_local! {
    static DEVICE_LIST: Cell<This> = const { Cell::new(null_mut()) };
    static ENDPOINT: Cell<This> = const { Cell::new(null_mut()) };
    static LAST: Cell<Option<(bool, f32)>> = const { Cell::new(None) };
}

/// Listens to the current output from now on. Without any sound device, or
/// without the audio service, there is simply nothing to hear.
pub unsafe fn listen(main: HWND) {
    MAIN.store(main as isize, Relaxed);
    let mut list = DEVICE_LIST.get();
    if list.is_null() {
        if CoCreateInstance(
            &ENUMERATOR,
            null_mut(),
            CLSCTX_ALL,
            &IID_ENUMERATOR,
            &mut list,
        ) < 0
        {
            return;
        }
        DEVICE_LIST.set(list);
        let own = &DEVICES as *const _ as This;
        call!(list, 6, (This), own);
    }
    detach();
    let mut device = null_mut();
    if call!(list, 4, (i32, i32, *mut This), 0, 0, &mut device) < 0 || device.is_null() {
        return;
    }
    let mut end = null_mut();
    let found = call!(
        device,
        3,
        (*const GUID, u32, This, *mut This),
        &IID_VOLUME,
        CLSCTX_ALL,
        null_mut(),
        &mut end
    );
    release(device);
    if found < 0 || end.is_null() {
        return;
    }
    ENDPOINT.set(end);
    let (mut level, mut muted) = (0f32, 0i32);
    if call!(end, 9, (*mut f32), &mut level) >= 0 && call!(end, 15, (*mut i32), &mut muted) >= 0 {
        LAST.set(Some((muted != 0, level)));
    }
    let own = &VOLUME as *const _ as This;
    call!(end, 3, (This), own);
}
unsafe fn detach() {
    let end = ENDPOINT.replace(null_mut());
    if !end.is_null() {
        let own = &VOLUME as *const _ as This;
        call!(end, 4, (This), own);
        release(end);
    }
    LAST.set(None);
}
pub unsafe fn stop() {
    detach();
    let list = DEVICE_LIST.replace(null_mut());
    if !list.is_null() {
        let own = &DEVICES as *const _ as This;
        call!(list, 7, (This), own);
        release(list);
    }
}
/// Which way it went: 1 louder, 2 quieter, 3 muted, 4 back again.
pub fn way(w: WPARAM, l: LPARAM) -> i32 {
    let now = (w != 0, f32::from_bits(l as u32));
    let last = LAST.replace(Some(now));
    match last {
        Some(old) if old == now => 0,
        Some((muted, _)) if muted != now.0 => 3 + muted as i32,
        Some((_, level)) if (level - now.1).abs() > 0.0005 => 1 + (level > now.1) as i32,
        _ => 0,
    }
}
