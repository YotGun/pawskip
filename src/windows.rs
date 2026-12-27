mod access;
mod news;
mod volume;
use crate::{
    app::*,
    model::{forget, Pt, HOTKEY, LEAVES, SYSTEM, TOYS},
    toys::Pose,
    ui::{H, W},
    watch,
};
use std::{
    cell::RefCell,
    io::{Read, Write},
    mem::size_of,
    os::windows::io::FromRawHandle,
    ptr::{null, null_mut},
    sync::atomic::{AtomicU32, Ordering::Relaxed},
    time::{Duration, Instant},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT},
        Security::SECURITY_ATTRIBUTES,
        System::{
            Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
            LibraryLoader::{GetModuleFileNameW, GetModuleHandleW},
            Pipes::CreatePipe,
            Power::*,
            Registry::*,
            SystemInformation::GetTickCount,
            Threading::*,
        },
        UI::{
            HiDpi::*,
            Input::{KeyboardAndMouse::*, *},
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
};

const TRAY: u32 = WM_APP + 11;
const SHOW: u32 = WM_APP + 12;
/// Asks a running copy to end.
const QUIT: u32 = WM_APP + 13;
const CLASS: *const u16 = w!("PawskipSettings");
fn cmd(kind: i32) -> i32 {
    paw_input(kind, 0., 0.)
}

unsafe fn canvas(width: i32, height: i32) -> (HBITMAP, *mut u8) {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as _,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = null_mut();
    let bmp = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    (bmp, bits as *mut u8)
}
fn copy_pixels(dst: &mut [u8], src: &[u8]) {
    for (to, from) in dst
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(src.as_chunks::<4>().0)
    {
        *to = [from[2], from[1], from[0], from[3]];
    }
}
unsafe fn bitmap(f: &Frame) -> HBITMAP {
    let (bmp, bits) = canvas(f.width as i32, f.height as i32);
    if !bmp.is_null() {
        let len = f.width as usize * f.height as usize * 4;
        copy_pixels(
            std::slice::from_raw_parts_mut(bits, len),
            std::slice::from_raw_parts(f.rgba, len),
        );
    }
    bmp
}

const BLEND: BLENDFUNCTION = BLENDFUNCTION {
    BlendOp: AC_SRC_OVER as u8,
    BlendFlags: 0,
    SourceConstantAlpha: 255,
    AlphaFormat: AC_SRC_ALPHA as u8,
};

/// The panel keeps one bitmap, so a playground frame only copies and presents
/// the small area that changed.
struct Surface {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    size: SIZE,
}
impl Surface {
    unsafe fn new(f: &Frame) -> Option<Self> {
        let size = SIZE {
            cx: f.width as i32,
            cy: f.height as i32,
        };
        let (bmp, bits) = canvas(size.cx, size.cy);
        if bmp.is_null() {
            return None;
        }
        let dc = CreateCompatibleDC(null_mut());
        let old = SelectObject(dc, bmp as _);
        Some(Self {
            dc,
            bmp,
            old,
            bits,
            size,
        })
    }
    unsafe fn present(&self, window: HWND, at: POINT, f: &Frame, area: [i32; 4]) -> bool {
        let [left, top, right, bottom] = area;
        GdiFlush();
        for y in top..bottom {
            let start = ((y * self.size.cx + left) * 4) as usize;
            let len = ((right - left).max(0) * 4) as usize;
            copy_pixels(
                std::slice::from_raw_parts_mut(self.bits.add(start), len),
                std::slice::from_raw_parts(f.rgba.add(start), len),
            );
        }
        let dirty = RECT {
            left,
            top,
            right,
            bottom,
        };
        let source = POINT::default();
        let mut info = UPDATELAYEREDWINDOWINFO {
            cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as _,
            hdcDst: null_mut(),
            pptDst: &at,
            psize: &self.size,
            hdcSrc: self.dc,
            pptSrc: &source,
            crKey: 0,
            pblend: &BLEND,
            dwFlags: ULW_ALPHA,
            prcDirty: &dirty,
        };
        if UpdateLayeredWindowIndirect(window, &info) != 0 {
            return true;
        }
        // Present everything if the partial update is refused.
        info.prcDirty = null();
        UpdateLayeredWindowIndirect(window, &info) != 0
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteDC(self.dc);
            DeleteObject(self.bmp as _);
        }
    }
}
thread_local! {static PANEL: RefCell<Option<Surface>> = const { RefCell::new(None) };}
thread_local! {static PETS: RefCell<Vec<(HWND, Surface)>> = const { RefCell::new(vec![]) };}
/// Every overlay keeps its bitmap, because a new one per frame costs more
/// than filling it.
unsafe fn display(window: HWND, at: POINT, f: Frame) -> bool {
    if f.rgba.is_null() {
        return false;
    }
    PETS.with_borrow_mut(|all| {
        let size = (f.width as i32, f.height as i32);
        all.retain(|(w, s)| *w != window || (s.size.cx, s.size.cy) == size);
        if !all.iter().any(|v| v.0 == window) {
            let Some(new) = Surface::new(&f) else {
                return false;
            };
            all.push((window, new));
        }
        let own = all.iter().find(|v| v.0 == window).unwrap();
        own.1.present(window, at, &f, [0, 0, size.0, size.1])
    })
}

/// `push` moves the picture away from the click point, which stays exact.
unsafe fn cursor_image(kind: u8, dpi: u8, pose: Pose, push: (i8, i8)) -> HCURSOR {
    let f = toy_frame(dpi as f32 / 32., kind as usize, pose);
    let spot = |v: i8, size: u32| (size as i32 / 2 - v as i32).clamp(0, size as i32 - 1) as u32;
    let color = bitmap(&f);
    let mask = CreateBitmap(f.width as _, f.height as _, 1, 1, null());
    let cursor = CreateIconIndirect(&ICONINFO {
        fIcon: 0,
        xHotspot: spot(push.0, f.width),
        yHotspot: spot(push.1, f.height),
        hbmMask: mask,
        hbmColor: color,
    });
    DeleteObject(mask);
    DeleteObject(color);
    cursor
}

/// Everything that tells two pointers apart: click point, mask and colors.
type Picture = (u32, u32, Vec<u32>, Vec<u32>);
unsafe fn picture(cursor: HCURSOR) -> Option<Picture> {
    let mut info = ICONINFO::default();
    if GetIconInfo(cursor, &mut info) == 0 {
        return None;
    }
    let read = |bmp: HBITMAP| {
        let mut size = BITMAP::default();
        if bmp.is_null()
            || GetObjectW(bmp as _, size_of::<BITMAP>() as _, &mut size as *mut _ as _) == 0
        {
            return vec![];
        }
        let (w, h) = (size.bmWidth.clamp(1, 512), size.bmHeight.clamp(1, 1024));
        let mut pixels = vec![0u32; (w * h) as usize];
        let mut head = BITMAPINFO::default();
        head.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as _;
        head.bmiHeader.biWidth = w;
        head.bmiHeader.biHeight = -h;
        head.bmiHeader.biPlanes = 1;
        head.bmiHeader.biBitCount = 32;
        let dc = GetDC(null_mut());
        GetDIBits(
            dc,
            bmp,
            0,
            h as _,
            pixels.as_mut_ptr() as _,
            &mut head,
            DIB_RGB_COLORS,
        );
        ReleaseDC(null_mut(), dc);
        pixels
    };
    let all = (
        info.xHotspot,
        info.yHotspot,
        read(info.hbmMask),
        read(info.hbmColor),
    );
    for bmp in [info.hbmMask, info.hbmColor] {
        if !bmp.is_null() {
            DeleteObject(bmp as _);
        }
    }
    Some(all)
}

/// Loads the pointers the user picked again. This is the only way back that is
/// right for every size, every display and animated pointers, and it works no
/// matter which process changed them.
unsafe fn restore_pointers() {
    SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), 0);
}

/// Windows says yes to the new pointer and keeps the old one, as some
/// compatibility layers do. Starting the helper again would not help.
const REFUSED: i32 = 7;

// The helper owns the temporary arrow. Its pipe closes even if the UI process
// crashes, so normal exit and unexpected exit use the same restoration path.
// If the helper itself is stopped, the UI process cleans up and starts it again.
unsafe fn cursor_owner() {
    let mut pipe = std::io::stdin().lock();
    let mut request = Packet::default();
    let mut shown = [NONE; 2];
    let mut before = None;
    let mut refused = false;
    while pipe.read_exact(&mut request).is_ok() {
        let [kind, diameter, x, y, ref pose @ ..] = request;
        let mut look = [0; Pose::SIZE];
        look.copy_from_slice(pose);
        if kind == NONE {
            if before.take().is_some() {
                restore_pointers();
            }
            shown = [NONE; 2];
            continue;
        }
        if before.is_none() {
            before = Some(picture(LoadCursorW(null_mut(), IDC_ARROW)));
        }
        let custom = cursor_image(
            kind,
            diameter.clamp(24, LARGEST),
            Pose::unpack(look),
            (x as i8, y as i8),
        );
        if custom.is_null() || SetSystemCursor(custom, OCR_NORMAL) == 0 {
            refused = true;
            break;
        }
        // Checking once per toy is enough. Later pictures only animate it.
        if shown == [NONE; 2] {
            refused = before == Some(picture(LoadCursorW(null_mut(), IDC_ARROW)));
            if refused {
                break;
            }
        }
        shown = [kind, diameter];
    }
    if before.is_some() {
        restore_pointers();
    }
    if refused {
        std::process::exit(REFUSED);
    }
}

/// The usual arrow in place of a toy.
const NONE: u8 = SYSTEM as u8;
/// The largest pointer in pixels. Its size travels in one byte.
const LARGEST: u8 = 240;
/// The helper process and the pipe that tells it what to do.
struct Helper {
    process: HANDLE,
    pipe: std::fs::File,
}
impl Helper {
    /// Windows shows a busy pointer for five seconds when a program starts
    /// another one, right where the toy should be. The standard library cannot
    /// switch that off, so this starts the helper by hand.
    unsafe fn start() -> Option<Self> {
        let mut exe = [0u16; 1024];
        let len = GetModuleFileNameW(null_mut(), exe.as_mut_ptr(), 1024) as usize;
        if len == 0 || len >= exe.len() {
            return None;
        }
        let mut line = vec![b'"' as u16];
        line.extend(&exe[..len]);
        line.extend("\" --cursor\0".encode_utf16());
        let share = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as _,
            bInheritHandle: 1,
            ..Default::default()
        };
        let (mut read, mut write) = (null_mut(), null_mut());
        if CreatePipe(&mut read, &mut write, &share, 0) == 0 {
            return None;
        }
        let pipe = std::fs::File::from_raw_handle(write as _);
        // If the helper held this end as well, it would never see it close.
        SetHandleInformation(write, HANDLE_FLAG_INHERIT, 0);
        let info = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as _,
            dwFlags: STARTF_USESTDHANDLES | STARTF_FORCEOFFFEEDBACK,
            hStdInput: read,
            ..Default::default()
        };
        let mut child = PROCESS_INFORMATION::default();
        let ok = CreateProcessW(
            exe.as_ptr(),
            line.as_mut_ptr(),
            null(),
            null(),
            1,
            0,
            null(),
            null(),
            &info,
            &mut child,
        );
        CloseHandle(read);
        if ok == 0 {
            return None;
        }
        CloseHandle(child.hThread);
        Some(Self {
            process: child.hProcess,
            pipe,
        })
    }
    /// The exit code, once it ended.
    unsafe fn ended(&self) -> Option<i32> {
        let mut code = 0;
        (WaitForSingleObject(self.process, 0) != WAIT_TIMEOUT).then(|| {
            GetExitCodeProcess(self.process, &mut code);
            code as i32
        })
    }
    /// Closes the pipe, which ends the helper after it brought the arrow back.
    unsafe fn stop(self) -> bool {
        let Self { process, pipe } = self;
        drop(pipe);
        let mut code = 1;
        if WaitForSingleObject(process, 3000) == WAIT_OBJECT_0 {
            GetExitCodeProcess(process, &mut code);
        } else {
            TerminateProcess(process, 1);
        }
        CloseHandle(process);
        code == 0
    }
}

/// Toy, size, distance from the click point and pose.
type Packet = [u8; 4 + Pose::SIZE];
struct CursorPipe {
    worker: Option<Helper>,
    last: Packet,
    sent: Instant,
    drawn: Option<(u8, u32, Pose)>,
    fallback: bool,
    /// When the helper ended without being asked.
    lost: Vec<Instant>,
    badge: HWND,
}
impl CursorPipe {
    fn new() -> Self {
        Self {
            worker: None,
            last: IDLE,
            sent: Instant::now(),
            drawn: None,
            fallback: false,
            lost: vec![],
            badge: null_mut(),
        }
    }
    /// Something ended the helper, which leaves its toy in place of the arrow.
    /// Bring the arrow back and start over, unless that keeps happening.
    unsafe fn helper_lost(&mut self, refused: bool) {
        if let Some(helper) = self.worker.take() {
            helper.stop();
        }
        restore_pointers();
        self.last = IDLE;
        self.lost.retain(|t| t.elapsed() < Duration::from_secs(300));
        self.lost.push(Instant::now());
        self.fallback = refused || self.lost.len() > 5;
    }
    /// `calm` means that the pointer rests, so fewer pictures will do.
    unsafe fn update(&mut self, kind: u8, size: u8, pose: Pose, push: Pt, calm: bool) {
        if self.fallback {
            return;
        }
        if let Some(code) = self.worker.as_ref().and_then(|w| w.ended()) {
            self.helper_lost(code == REFUSED);
            if self.fallback {
                return;
            }
        }
        let mut packet = IDLE;
        if kind != NONE {
            let far = |v: f32| (v * size as f32 / 32.).round() as i8 as u8;
            packet[..4].copy_from_slice(&[kind, size, far(push.0), far(push.1)]);
            packet[4..].copy_from_slice(&pose.pack());
        }
        // The system pointer changes at most thirty times a second. Its
        // position still follows the mouse without any delay. A toy at rest
        // hardly moves, and every new picture makes all of Windows look up.
        let gap = match (
            calm,
            kind == NONE || (push.0, push.1) != (0., 0.) || kind == 6,
        ) {
            (false, _) => 32,
            (true, true) => 50,
            (true, false) => 100,
        };
        let same = self.last[..2] == packet[..2];
        if self.last == packet || (same && self.sent.elapsed() < Duration::from_millis(gap)) {
            return;
        }
        self.sent = Instant::now();
        if self.worker.is_none() {
            self.worker = Helper::start();
        }
        if self
            .worker
            .as_mut()
            .is_some_and(|helper| helper.pipe.write_all(&packet).is_ok())
        {
            self.last = packet;
        } else {
            self.helper_lost(false);
        }
    }
    unsafe fn show_badge(&mut self, m: POINT, scale: f32, kind: u8, pose: Pose, push: Pt) {
        if !self.fallback {
            return;
        }
        if kind == NONE {
            if !self.badge.is_null() && IsWindowVisible(self.badge) != 0 {
                ShowWindow(self.badge, SW_HIDE);
            }
            return;
        }
        if self.badge.is_null() {
            self.badge = overlay();
        }
        if self.badge.is_null() {
            return;
        }
        let at = POINT {
            x: m.x + (push.0 * scale) as i32,
            y: m.y + ((push.1 - 2.) * scale) as i32,
        };
        let style = Some((kind, scale.to_bits(), pose));
        if IsWindowVisible(self.badge) == 0 || self.drawn != style {
            display(self.badge, at, toy_frame(scale, kind as usize, pose));
            self.drawn = style;
        }
        SetWindowPos(
            self.badge,
            HWND_TOPMOST,
            at.x,
            at.y,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
    }
}
impl Drop for CursorPipe {
    fn drop(&mut self) {
        if !self.badge.is_null() {
            unsafe {
                DestroyWindow(self.badge);
            }
        }
        if let Some(helper) = self.worker.take() {
            // It restores the arrow on its way out, unless it is gone already.
            unsafe {
                if !helper.stop() {
                    restore_pointers();
                }
            }
        }
    }
}

const IDLE: Packet = {
    let mut p = [0; 4 + Pose::SIZE];
    p[0] = NONE;
    p
};

const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
/// Task Manager keeps its own switch here. An odd first byte means off.
const APPROVED: *const u16 =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const NAME: *const u16 = w!("Pawskip");
/// The quoted path of this program, ready for the registry.
fn startup_line() -> Option<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let exe = std::env::current_exe().ok()?;
    let mut line = vec![b'"' as u16];
    line.extend(exe.as_os_str().encode_wide());
    line.extend("\" --startup\0".encode_utf16());
    Some(line)
}
unsafe fn read_value(key: *const u16, kind: u32, into: &mut [u8]) -> Option<usize> {
    let mut size = into.len() as u32;
    let ok = RegGetValueW(
        HKEY_CURRENT_USER,
        key,
        NAME,
        kind,
        null_mut(),
        into.as_mut_ptr() as _,
        &mut size,
    );
    (ok == ERROR_SUCCESS).then_some(size as usize)
}
unsafe fn number(key: *const u16, name: *const u16) -> Option<u32> {
    let (mut value, mut size) = (0u32, 4u32);
    let ok = RegGetValueW(
        HKEY_CURRENT_USER,
        key,
        name,
        RRF_RT_REG_DWORD,
        null_mut(),
        &mut value as *mut u32 as _,
        &mut size,
    );
    (ok == ERROR_SUCCESS).then_some(value)
}
/// How much larger than usual the pointer is, as set in the accessibility
/// settings. The usual size is 32.
unsafe fn pointer_size() -> f32 {
    let size = number(w!("Control Panel\\Cursors"), w!("CursorBaseSize"));
    size.unwrap_or(32).clamp(32, 256) as f32 / 32.
}
unsafe fn starts_with_windows() -> bool {
    let mut approved = [0u8; 12];
    let off =
        read_value(APPROVED, RRF_RT_REG_BINARY, &mut approved).is_some() && approved[0] & 1 != 0;
    let mut line = [0u8; 4096];
    !off && read_value(RUN, RRF_RT_REG_SZ, &mut line).is_some()
}
unsafe fn write_startup() {
    if let Some(line) = startup_line() {
        let bytes = line.len() as u32 * 2;
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            REG_SZ,
            line.as_ptr() as _,
            bytes,
        );
    }
}
unsafe fn set_startup(on: bool) {
    if on {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED, NAME);
        write_startup();
    } else {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME);
    }
    report_startup();
}
unsafe fn report_startup() {
    paw_input(18, starts_with_windows() as i32 as f32, 0.);
}

unsafe fn tray(hwnd: HWND, mode: u32) -> bool {
    let mut info = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as _,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: TRAY,
        hIcon: LoadIconW(GetModuleHandleW(null()), 1 as _),
        ..Default::default()
    };
    if info.hIcon.is_null() {
        info.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
    }
    for (c, dest) in "Pawskip".encode_utf16().zip(info.szTip.iter_mut()) {
        *dest = c;
    }
    Shell_NotifyIconW(mode, &info) != 0
}
unsafe fn show(hwnd: HWND) {
    cmd(9);
    report_startup();
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
}
/// Follows the setting for the X. The tray icon and the pet outlive the panel.
unsafe fn close(hwnd: HWND, action: i32) {
    match action {
        2 => {
            ShowWindow(hwnd, SW_HIDE);
        }
        3 => PostQuitMessage(0),
        4 | 5 => set_startup(action == 4),
        6 => news::check(hwnd),
        7 => {
            ShellExecuteW(
                hwnd,
                w!("open"),
                w!("https://github.com/YotGun/pawskip/releases/latest"),
                null(),
                null(),
                SW_SHOWNORMAL,
            );
        }
        _ => {}
    }
}
unsafe fn menu(hwnd: HWND) {
    let mut pos = POINT::default();
    GetCursorPos(&mut pos);
    let menu = CreatePopupMenu();
    AppendMenuW(menu, MF_STRING, 1, w!("Open Pawskip"));
    AppendMenuW(
        menu,
        MF_STRING,
        2,
        if cmd(10) == 0 {
            w!("Pause")
        } else {
            w!("Resume")
        },
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, 3, w!("Quit Pawskip"));
    SetForegroundWindow(hwnd);
    SetTimer(hwnd, 2, 10, None);
    let choice = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        pos.x,
        pos.y,
        0,
        hwnd,
        null(),
    );
    KillTimer(hwnd, 2);
    DestroyMenu(menu);
    match choice {
        1 => show(hwnd),
        2 => {
            cmd(8);
        }
        3 => {
            PostQuitMessage(0);
        }
        _ => {}
    }
    PostMessageW(hwnd, WM_NULL, 0, 0);
}

unsafe fn panel_scale(hwnd: HWND) -> f32 {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as _,
        ..Default::default()
    };
    GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info);
    let usable = (info.rcWork.bottom - info.rcWork.top - 16) as f32 / H;
    (GetDpiForWindow(hwnd) as f32 / 96.).min(usable).max(0.5)
}
unsafe fn draw_panel(hwnd: HWND, force: bool) -> bool {
    let mut r = RECT::default();
    GetWindowRect(hwnd, &mut r);
    let Some((f, mut area)) = panel_page(panel_scale(hwnd), force) else {
        return false;
    };
    let at = POINT {
        x: r.left,
        y: r.top,
    };
    PANEL.with_borrow_mut(|slot| {
        let fits = |s: &Surface| (s.size.cx, s.size.cy) == (f.width as i32, f.height as i32);
        if !slot.as_ref().is_some_and(fits) {
            *slot = Surface::new(&f);
            area = [0, 0, f.width as i32, f.height as i32];
        }
        slot.as_ref().is_some_and(|s| s.present(hwnd, at, &f, area))
    })
}

unsafe extern "system" fn events(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        SHOW => show(hwnd),
        QUIT => PostQuitMessage(0),
        volume::CHANGED => {
            let way = volume::way(w, l);
            if way > 0 {
                paw_input(20, way as f32, 0.);
                look(hwnd);
            }
        }
        volume::MOVED => volume::listen(hwnd),
        news::ARRIVED => {
            let text = Box::from_raw(w as *mut Vec<u8>);
            paw_news(text.as_ptr(), text.len() as u32);
        }
        access::PRESSED => {
            close(hwnd, w as i32);
            access::tell_change(hwnd);
        }
        WM_HOTKEY => {
            cmd(8);
            look(hwnd);
        }
        WM_GETOBJECT if l as i32 == OBJID_CLIENT => return access::object(w),
        WM_SETFOCUS => access::tell_focus(hwnd),
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => {
            paw_input(29, access::wishes() as f32, 0.);
            return DefWindowProcW(hwnd, msg, w, l);
        }
        WM_SETCURSOR if l as u32 & 0xffff == HTCLIENT => {
            let id = if cmd(24) != 0 { IDC_HAND } else { IDC_ARROW };
            SetCursor(LoadCursorW(null_mut(), id));
            return 1;
        }
        // Only seen while a menu or a drag has the message loop.
        WM_TIMER => look(hwnd),
        WM_SHOWWINDOW if w == 0 => {
            cmd(13);
            PANEL.with_borrow_mut(|p| *p = None);
            return DefWindowProcW(hwnd, msg, w, l);
        }
        WM_CLOSE => close(hwnd, cmd(16)),
        WM_ENDSESSION if w != 0 => PostQuitMessage(0),
        WM_DESTROY => PostQuitMessage(0),
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
            let scale = panel_scale(hwnd);
            let x = l as i16 as f32 / scale;
            let y = (l >> 16) as i16 as f32 / scale;
            let op = match msg {
                WM_LBUTTONDOWN => 1,
                WM_LBUTTONUP => 2,
                _ => 0,
            };
            let action = paw_input(op, x, y);
            if action == 1 {
                ReleaseCapture();
                SetTimer(hwnd, 2, 10, None);
                SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as _, 0);
                KillTimer(hwnd, 2);
            } else if action >= 2 {
                close(hwnd, action);
            } else if op == 1 {
                SetCapture(hwnd);
            } else if op == 2 {
                ReleaseCapture();
                access::tell_change(hwnd);
            }
        }
        WM_DPICHANGED => {
            let r = &*(l as *const RECT);
            SetWindowPos(
                hwnd,
                null_mut(),
                r.left,
                r.top,
                0,
                0,
                SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            cmd(9);
        }
        WM_KEYDOWN => match w as u16 {
            VK_ESCAPE => {
                ShowWindow(hwnd, SW_HIDE);
            }
            VK_TAB => {
                cmd(if GetKeyState(VK_SHIFT as i32) < 0 {
                    4
                } else {
                    3
                });
                access::tell_focus(hwnd);
            }
            VK_SPACE | VK_RETURN => {
                close(hwnd, cmd(5));
                access::tell_change(hwnd);
            }
            VK_LEFT | VK_DOWN => {
                cmd(6);
                access::tell_focus(hwnd);
                access::tell_change(hwnd);
            }
            VK_RIGHT | VK_UP => {
                cmd(7);
                access::tell_focus(hwnd);
                access::tell_change(hwnd);
            }
            _ => {}
        },
        WM_INPUT => {
            // Raw input reports the wheel wherever the pointer is.
            let mut raw = RAWINPUT::default();
            let mut size = size_of::<RAWINPUT>() as u32;
            let head = size_of::<RAWINPUTHEADER>() as u32;
            let got = GetRawInputData(l as _, RID_INPUT, &mut raw as *mut _ as _, &mut size, head);
            if got != u32::MAX {
                report(&raw);
            }
            return DefWindowProcW(hwnd, msg, w, l);
        }
        TRAY => match l as u32 {
            WM_LBUTTONUP => show(hwnd),
            WM_RBUTTONUP => menu(hwnd),
            _ => {}
        },
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    0
}

/// One report from a mouse, wherever the pointer is.
unsafe fn report(raw: &RAWINPUT) {
    if raw.header.dwType != RIM_TYPEMOUSE {
        return;
    }
    let mouse = &raw.data.mouse;
    if mouse.usFlags & MOUSE_MOVE_ABSOLUTE == 0 {
        let far = |v: i32| v.unsigned_abs().min(1000);
        NUDGED.fetch_add(far(mouse.lLastX) + far(mouse.lLastY), Relaxed);
    }
    let wheel = mouse.Anonymous.Anonymous;
    // One notch is 120, which feels like 40 points. To the right is positive
    // here, and the page moves the other way.
    let turn = wheel.usButtonData as i16 as f32 / 3.;
    let (up, side) = (RI_MOUSE_WHEEL, RI_MOUSE_HWHEEL);
    if wheel.usButtonFlags as u32 & (up | side) != 0 {
        WHEELED.store(GetTickCount(), Relaxed);
        if wheel.usButtonFlags as u32 & up != 0 {
            paw_input(19, 0., turn);
        } else {
            paw_input(19, -turn, 0.);
        }
    }
}
/// Takes all waiting reports in one go. A gaming mouse sends a thousand a
/// second, which is far too many to look at each of them on its own.
unsafe fn reports() {
    let mut store = [RAWINPUT::default(); 64];
    let head = size_of::<RAWINPUTHEADER>() as u32;
    loop {
        let mut size = size_of_val(&store) as u32;
        let count = GetRawInputBuffer(store.as_mut_ptr(), &mut size, head);
        if count == 0 || count == u32::MAX {
            return;
        }
        let mut at = store.as_ptr();
        for _ in 0..count {
            report(&*at);
            // Reports vary in length and start at multiples of eight.
            let step = ((*at).header.dwSize as usize + 7) & !7;
            at = at.byte_add(step);
        }
    }
}

/// On battery, Windows may run the pet on its efficient cores at a low clock.
/// Returns 1 on battery and 2 while the system saves energy.
unsafe fn power(last: u8) -> u8 {
    let mut now = SYSTEM_POWER_STATUS::default();
    if GetSystemPowerStatus(&mut now) == 0 {
        return last;
    }
    let saver = if now.SystemStatusFlag == 1 {
        2
    } else {
        (now.ACLineStatus == 0) as u8
    };
    if saver != last {
        paw_input(22, saver as f32, 0.);
        let slow = PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: if saver > 0 { slow } else { 0 },
            StateMask: if saver > 0 { slow } else { 0 },
        };
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            &state as *const _ as _,
            size_of_val(&state) as _,
        );
    }
    saver
}

unsafe fn overlay() -> HWND {
    CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT,
        w!("PawskipPet"),
        w!("Pawskip companion"),
        WS_POPUP,
        0,
        0,
        20,
        20,
        null_mut(),
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    )
}
unsafe fn make_windows() -> (HWND, HWND) {
    let h = GetModuleHandleW(null());
    let mut class = WNDCLASSW {
        hInstance: h,
        lpszClassName: CLASS,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        lpfnWndProc: Some(events),
        hIcon: LoadIconW(h, 1 as _),
        ..Default::default()
    };
    RegisterClassW(&class);
    class.lpszClassName = w!("PawskipPet");
    class.lpfnWndProc = Some(DefWindowProcW);
    RegisterClassW(&class);
    let flags = WS_EX_TOOLWINDOW | WS_EX_LAYERED;
    let main = CreateWindowExW(
        flags,
        CLASS,
        w!("Pawskip"),
        WS_POPUP,
        0,
        0,
        20,
        20,
        null_mut(),
        null_mut(),
        h,
        null(),
    );
    let pet = overlay();
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as _,
        ..Default::default()
    };
    GetMonitorInfoW(MonitorFromWindow(main, MONITOR_DEFAULTTOPRIMARY), &mut info);
    let r = info.rcWork;
    let scale = panel_scale(main);
    SetWindowPos(
        main,
        null_mut(),
        (r.left + r.right - (W * scale) as i32) / 2,
        (r.top + r.bottom - (H * scale) as i32) / 2,
        0,
        0,
        SWP_NOSIZE | SWP_NOZORDER,
    );
    (main, pet)
}

/// What the last look at the pointer found.
#[derive(Default)]
struct Trail {
    at: POINT,
    moved: u32,
    walking: u32,
    free: u32,
    /// The pet had to leave, for example for a game.
    cleared: bool,
    monitor: isize,
    /// The last unusual pointer and whether it has no picture at all.
    odd: (isize, bool),
    raised: u32,
    stuck: isize,
    checked: u32,
    plugged: u32,
    saver: u8,
    /// How much larger than usual the pointer is.
    large: f32,
    /// Whether the front window covers this display, and when that was asked.
    full: (bool, u32),
    /// The shortcut belongs to this program, and when it was last refused.
    hotkey: bool,
    refused: u32,
}
/// The most looks a second, or zero for every refresh.
static CAP: AtomicU32 = AtomicU32::new(0);
/// How far the mouse itself moved since the pointer last did.
static NUDGED: AtomicU32 = AtomicU32::new(0);
/// When a wheel last turned.
static WHEELED: AtomicU32 = AtomicU32::new(0);

/// Everything one look needs. It lives here so that the pet also keeps going
/// while a menu or a window drag runs its own message loop.
struct Live {
    pet: HWND,
    pipe: CursorPipe,
    trail: Trail,
}
thread_local! {static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };}
unsafe fn look(main: HWND) {
    LIVE.with(|live| {
        if let Ok(mut live) = live.try_borrow_mut() {
            if let Some(l) = live.as_mut() {
                tick(main, l.pet, &mut l.pipe, &mut l.trail);
                listen_for_shortcut(main, &mut l.trail);
            }
        }
    });
    let mut length = 0;
    let wave = paw_sound(&mut length);
    if !wave.is_null() {
        let how = SND_MEMORY | SND_ASYNC | SND_NODEFAULT;
        PlaySoundW(wave as _, null_mut(), how);
    }
}
/// Pauses from every program. Another one may own these keys already, and then
/// they stay with it.
unsafe fn listen_for_shortcut(main: HWND, trail: &mut Trail) {
    let want = paw_input(31, HOTKEY as f32, 0.) != 0;
    if want == trail.hotkey {
        return;
    }
    if !want {
        UnregisterHotKey(main, 1);
        trail.hotkey = false;
        return;
    }
    let now = GetTickCount();
    if trail.refused != 0 && now.wrapping_sub(trail.refused) < 30_000 {
        return;
    }
    let keys = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
    trail.hotkey = RegisterHotKey(main, 1, keys, VK_F9 as u32) != 0;
    trail.refused = now.max(1);
}

/// Some games keep the pointer on and give it an empty picture.
unsafe fn blank(cursor: HCURSOR) -> bool {
    let Some((_, _, mask, color)) = picture(cursor) else {
        return false;
    };
    // The mask keeps the screen where it is white. Without a color picture its
    // lower half holds the ink.
    let empty = if color.is_empty() {
        let (keep, ink) = mask.split_at(mask.len() / 2);
        keep.iter().all(|p| p & 0xffffff != 0) && ink.iter().all(|p| p & 0xffffff == 0)
    } else {
        color.iter().all(|p| *p == 0) && mask.iter().all(|p| p & 0xffffff != 0)
    };
    empty && !mask.is_empty()
}

/// Whether the front window has no frame and covers the whole display.
unsafe fn covers(front: HWND, screen: &RECT) -> bool {
    let mut r = RECT::default();
    if front.is_null() || GetWindowRect(front, &mut r) == 0 {
        return false;
    }
    let framed = GetWindowLongW(front, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION;
    !framed
        && !matches!(class(front).as_str(), "Progman" | "WorkerW")
        && r.left <= screen.left
        && r.top <= screen.top
        && r.right >= screen.right
        && r.bottom >= screen.bottom
}
unsafe fn class(window: HWND) -> String {
    let mut name = [0u16; 64];
    let len = GetClassNameW(window, name.as_mut_ptr(), 64).max(0) as usize;
    String::from_utf16_lossy(&name[..len])
}
/// Browsers, editors and office programs, where people type in full screen.
fn writes(class: &str) -> bool {
    const KNOWN: [&str; 12] = [
        "Chrome_WidgetWin_",
        "MozillaWindowClass",
        "ApplicationFrameWindow",
        "CabinetWClass",
        "Notepad",
        "CASCADIA_HOSTING_WINDOW_CLASS",
        "ConsoleWindowClass",
        "OpusApp",
        "XLMAIN",
        "PPTFrameClass",
        "SunAwtFrame",
        "TscShellContainerClass",
    ];
    KNOWN.iter().any(|k| class.starts_with(k))
}
/// A full screen program that nobody writes in, or a pointer that is fenced
/// in. Nobody loses a pet over typing there. The second answer is whether the
/// arrow keys would walk there.
unsafe fn plays(front: HWND, screen: &RECT) -> (bool, bool) {
    let mut fence = RECT::default();
    let (w, h) = (
        GetSystemMetrics(SM_CXVIRTUALSCREEN),
        GetSystemMetrics(SM_CYVIRTUALSCREEN),
    );
    let fenced = GetClipCursor(&mut fence) != 0
        && (fence.right - fence.left < w || fence.bottom - fence.top < h);
    let mut game = covers(front, screen) && !writes(&class(front));
    if game {
        // A blinking text mark means writing, whatever the program is called.
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as _,
            ..Default::default()
        };
        let thread = GetWindowThreadProcessId(front, null_mut());
        game = GetGUIThreadInfo(thread, &mut info) == 0 || info.hwndCaret.is_null();
    }
    (fenced || game, game)
}
/// Walking keys stay down, letters do not. The scan codes are the places of
/// WASD, which other keyboards label differently.
unsafe fn walks(front: HWND, arrows: bool) -> bool {
    let layout = GetKeyboardLayout(GetWindowThreadProcessId(front, null_mut()));
    let down = |key: u32| key != 0 && GetAsyncKeyState(key as i32) < 0;
    [0x11, 0x1e, 0x1f, 0x20]
        .iter()
        .any(|k| down(MapVirtualKeyExW(*k, MAPVK_VSC_TO_VK, layout)))
        || arrows
            && [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN]
                .iter()
                .any(|k| down(*k as u32))
}

/// Menus, the taskbar and other windows that stay on top land above the pet
/// when they open. This puts the pet back in front of whatever came last.
unsafe fn raise(pet: HWND, badge: HWND, trail: &mut Trail, now: u32) {
    // Thirty looks a second are quick enough to seem instant.
    if now.wrapping_sub(trail.checked) < 30 {
        return;
    }
    trail.checked = now;
    let above = || {
        let mut w = pet;
        for _ in 0..200 {
            w = GetWindow(w, GW_HWNDPREV);
            if w.is_null() || (w != badge && IsWindowVisible(w) != 0) {
                break;
            }
        }
        w as isize
    };
    let first = above();
    if first == 0 {
        trail.stuck = 0;
        return;
    }
    // The Start menu and a few other parts of Windows live on a higher shelf.
    // Trying again right away helps only once something new is in the way.
    let pause = if first == trail.stuck { 1000 } else { 40 };
    if now.wrapping_sub(trail.raised) < pause {
        return;
    }
    trail.raised = now;
    let flags = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING;
    for w in [pet, badge] {
        if !w.is_null() {
            SetWindowPos(w, HWND_TOPMOST, 0, 0, 0, 0, flags);
        }
    }
    trail.stuck = above();
}

/// Refreshes per second of the display under the pointer.
static HZ: AtomicU32 = AtomicU32::new(60);
unsafe fn follow_display(mon: HMONITOR) {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as _;
    let mut mode = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as _,
        ..Default::default()
    };
    if GetMonitorInfoW(mon, &mut info as *mut _ as _) != 0
        && EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) != 0
        && mode.dmDisplayFrequency > 1
    {
        HZ.store(mode.dmDisplayFrequency.clamp(24, 500), Relaxed);
    }
}

/// Sets `beat` for every refresh while `go` is set. The compositor gives the
/// exact moment. A display that is faster than the compositor, or a missing
/// compositor, is paced by a precise timer instead.
unsafe fn metronome(go: isize, beat: isize) {
    let mut count = 0;
    let (go, beat) = (go as HANDLE, beat as HANDLE);
    let timer = CreateWaitableTimerExW(
        null(),
        null(),
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
        TIMER_ALL_ACCESS,
    );
    while WaitForSingleObject(go, INFINITE) == WAIT_OBJECT_0 {
        let hz = HZ.load(Relaxed);
        let start = Instant::now();
        let mut timing = DWM_TIMING_INFO {
            cbSize: size_of::<DWM_TIMING_INFO>() as _,
            ..std::mem::zeroed()
        };
        let composed = if DwmGetCompositionTimingInfo(null_mut(), &mut timing) == 0 {
            let r = timing.rateRefresh;
            r.uiNumerator / r.uiDenominator.max(1)
        } else {
            0
        };
        let synced = composed + 4 >= hz && DwmFlush() == 0;
        let spent = start.elapsed();
        if !synced || spent < Duration::from_micros(500) {
            let rest = Duration::from_micros(1_000_000 / hz as u64).saturating_sub(spent);
            let due = -(rest.as_nanos() as i64 / 100);
            if timer.is_null() || SetWaitableTimer(timer, &due, 0, None, null(), 0) == 0 {
                std::thread::sleep(rest);
            } else {
                WaitForSingleObject(timer, INFINITE);
            }
        }
        // Skipping whole refreshes keeps the remaining ones evenly spaced.
        let cap = CAP.load(Relaxed);
        count += 1;
        if cap == 0 || count >= (hz + cap / 2) / cap {
            count = 0;
            SetEvent(beat);
        }
    }
}

unsafe fn tick(main: HWND, pet: HWND, pipe: &mut CursorPipe, trail: &mut Trail) {
    let mut cursor = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as _,
        ..Default::default()
    };
    // Games either hide the pointer or show no picture at all.
    let valid = GetCursorInfo(&mut cursor) != 0
        && cursor.flags == CURSOR_SHOWING
        && !cursor.hCursor.is_null();
    let m = cursor.ptScreenPos;
    let over = WindowFromPoint(m) == main;
    if IsWindowVisible(main) != 0 {
        if !over && GetCapture() != main {
            paw_input(0, -1., -1.);
        }
        draw_panel(main, false);
    }
    let now = GetTickCount();
    if trail.plugged == 0 || now.wrapping_sub(trail.plugged) > 4000 {
        trail.plugged = now;
        trail.saver = power(trail.saver);
        trail.large = pointer_size();
    }
    let moved = (m.x, m.y) != (trail.at.x, trail.at.y);
    let mon = MonitorFromPoint(m, MONITOR_DEFAULTTONEAREST);
    if trail.monitor != mon as isize {
        // The pet follows in from the edge the pointer crossed.
        if trail.monitor != 0 {
            cmd(17);
        }
        trail.monitor = mon as isize;
        follow_display(mon);
    }
    let (mut dx, mut dy) = (96, 96);
    GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    let scale = dx.max(48) as f32 / 96.;
    let pause = cmd(10) != 0;
    let size = GetSystemMetricsForDpi(SM_CXCURSOR, dx) as f32 * trail.large;
    let size = size.clamp(24., LARGEST as f32) as u8;
    let arrow = cursor.hCursor == LoadCursorW(null_mut(), IDC_ARROW);
    let text = cursor.hCursor == LoadCursorW(null_mut(), IDC_IBEAM);
    let link = cursor.hCursor == LoadCursorW(null_mut(), IDC_HAND);
    // Links, resizing, moving, waiting and denied drops keep the exact system
    // pointer. Crosshairs and capture tools clear the pet instead.
    let known = text
        || link
        || [
            IDC_SIZENS,
            IDC_SIZEWE,
            IDC_SIZENWSE,
            IDC_SIZENESW,
            IDC_SIZEALL,
            IDC_NO,
            IDC_WAIT,
            IDC_APPSTARTING,
            IDC_HELP,
        ]
        .iter()
        .any(|id| cursor.hCursor == LoadCursorW(null_mut(), *id));
    let cross = cursor.hCursor == LoadCursorW(null_mut(), IDC_CROSS);
    let busy = [IDC_WAIT, IDC_APPSTARTING]
        .iter()
        .any(|id| cursor.hCursor == LoadCursorW(null_mut(), *id));
    // The low bit also reports a tap that ended between two polls.
    let mut buttons = 0;
    let mut held = false;
    let swapped = GetSystemMetrics(SM_SWAPBUTTON) != 0;
    let (left, right) = if swapped {
        (VK_RBUTTON, VK_LBUTTON)
    } else {
        (VK_LBUTTON, VK_RBUTTON)
    };
    for (bit, key) in [(1, left), (2, right), (4, VK_MBUTTON)] {
        let state = GetAsyncKeyState(key as i32);
        buttons |= if state != 0 { bit } else { 0 };
        held |= state < 0;
    }
    if moved || buttons != 0 {
        trail.moved = now;
    }
    trail.at = m;
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as _,
        ..Default::default()
    };
    if GetMonitorInfoW(mon, &mut info) == 0 {
        return;
    }
    let front = GetForegroundWindow();
    if now.wrapping_sub(trail.full.1) > 300 {
        let leaves = paw_input(31, LEAVES as f32, 0.) != 0;
        let own = front == main;
        trail.full = (leaves && !own && covers(front, &info.rcMonitor), now);
    }
    // The upper edge of a taskbar at the bottom, for sitting on it.
    let ledge = info.rcWork.bottom < info.rcMonitor.bottom;
    let ledge = ledge as i32 * (info.rcWork.bottom - info.rcMonitor.top);
    paw_input(30, 0., ledge as f32 / scale);
    let mut flags = 0;
    let mut set = |bit: u32, on: bool| flags |= if on { bit } else { 0 };
    set(watch::MOVED, moved);
    set(watch::HELD, held);
    set(watch::ARROW, arrow);
    set(watch::KNOWN, known);
    set(watch::CROSS, cross);
    set(watch::BUSY, busy);
    set(watch::AWAY, over || pause || trail.full.0);
    let mut visible = valid;
    if valid && !arrow && !known && !cross {
        if trail.odd.0 != cursor.hCursor as isize {
            trail.odd = (cursor.hCursor as isize, blank(cursor.hCursor));
        }
        visible = !trail.odd.1;
    }
    set(watch::VISIBLE, visible);
    if visible || moved {
        trail.free = now;
        NUDGED.store(0, Relaxed);
    }
    // The last input being newer than the mouse and its wheel means a key.
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as _,
        dwTime: 0,
    };
    let known_input = GetLastInputInfo(&mut last) != 0;
    let newer = |than: u32| last.dwTime.wrapping_sub(than) as i32 > 40;
    let keyed = known_input
        && newer(trail.moved)
        && newer(WHEELED.load(Relaxed))
        && now.wrapping_sub(last.dwTime) < 1000
        && ![VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
            .iter()
            .any(|k| GetAsyncKeyState(*k as i32) < 0);
    if visible {
        trail.walking = now;
    } else {
        let (game, full) = plays(front, &info.rcMonitor);
        if !walks(front, full) {
            trail.walking = now;
        }
        let walking = now.wrapping_sub(trail.walking) > 600;
        set(watch::KEYED, keyed);
        // A mouse that moves without the pointer means that it is locked. A
        // desk that shakes a little does not.
        let locked = now.wrapping_sub(trail.free) > 100 && NUDGED.load(Relaxed) > 40;
        set(watch::GAME, locked || walking || game);
    }
    let answer = paw_watch(now, flags);
    let clear = answer & watch::CLEAR != 0;
    trail.cleared = answer & watch::SHOW == 0;
    // Without the pet the arrow is a plain arrow again. That goes for the
    // panel, a pause, games, full screen and pointers this does not know.
    let kind = if trail.cleared { NONE } else { cmd(11) as u8 };
    let (pose, push) = toy_pose();
    let calm = now.wrapping_sub(trail.moved) > 300;
    pipe.update(kind, size, pose, push, calm);
    let badge = if valid && arrow { kind } else { NONE };
    pipe.show_badge(m, scale * trail.large, badge, pose, push);
    if trail.cleared {
        if IsWindowVisible(pet) != 0 {
            ShowWindow(pet, SW_HIDE);
            cmd(12);
        }
        return;
    }
    let r = info.rcMonitor;
    let f = paw_pet(
        (m.x - r.left) as f32 / scale,
        (m.y - r.top) as f32 / scale,
        (r.right - r.left) as f32 / scale,
        (r.bottom - r.top) as f32 / scale,
        scale,
        buttons,
        clear as i32 | (busy as i32) << 1 | (link as i32) << 2 | (keyed as i32) << 3,
    );
    let at = POINT {
        x: r.left + (f.x * scale).round() as i32,
        y: r.top + (f.y * scale).round() as i32,
    };
    if f.rgba.is_null() && f.width > 0 {
        // Only its place changed.
        let flags = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOSENDCHANGING;
        SetWindowPos(pet, null_mut(), at.x, at.y, 0, 0, flags);
    } else if display(pet, at, f) && IsWindowVisible(pet) == 0 {
        SetWindowPos(
            pet,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE | SWP_SHOWWINDOW,
        );
    }
    if IsWindowVisible(pet) != 0 {
        raise(pet, pipe.badge, trail, now);
    }
}

/// Ends a running copy and removes everything it saved on this computer. The
/// program itself is a single file, which the user deletes.
unsafe fn uninstall(quiet: bool) {
    let title = w!("Uninstall Pawskip");
    let question = w!(
        "This ends Pawskip, turns off its start with Windows and deletes its settings. Continue?"
    );
    if !quiet
        && MessageBoxW(
            null_mut(),
            question,
            title,
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        ) != IDYES
    {
        return;
    }
    let hwnd = FindWindowW(CLASS, null());
    if !hwnd.is_null() {
        let mut id = 0;
        GetWindowThreadProcessId(hwnd, &mut id);
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, id);
        PostMessageW(hwnd, QUIT, 0, 0);
        let gone = process.is_null() || WaitForSingleObject(process, 5000) == WAIT_OBJECT_0;
        if !process.is_null() {
            CloseHandle(process);
        }
        if !gone {
            if !quiet {
                let text = w!(
                    "Pawskip is still running. Please quit it from the tray icon and try again."
                );
                MessageBoxW(null_mut(), text, title, MB_OK | MB_ICONWARNING);
            }
            std::process::exit(1);
        }
    }
    RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME);
    RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED, NAME);
    forget();
    restore_pointers();
    if !quiet {
        let text = w!("Pawskip is off and its settings are gone. You can now delete Pawskip.exe.");
        MessageBoxW(null_mut(), text, title, MB_OK | MB_ICONINFORMATION);
    }
}

unsafe fn start() {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let arg = std::env::args().nth(1);
    if arg.as_deref() == Some("--cursor") {
        cursor_owner();
        return;
    }
    if arg.as_deref() == Some("--uninstall") {
        uninstall(std::env::args().nth(2).as_deref() == Some("--quiet"));
        return;
    }
    let mutex = CreateMutexW(null(), 0, w!("Local\\Pawskip-0.1"));
    if GetLastError() == ERROR_ALREADY_EXISTS {
        let hwnd = FindWindowW(CLASS, null());
        if !hwnd.is_null() && arg.as_deref() != Some("--startup") {
            // Only the program that was just started may bring a window to the
            // front, so it hands that right to the running copy.
            let mut id = 0;
            GetWindowThreadProcessId(hwnd, &mut id);
            AllowSetForegroundWindow(id);
            PostMessageW(hwnd, SHOW, 0, 0);
        }
        if !mutex.is_null() {
            CloseHandle(mutex);
        }
        return;
    }
    CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
    paw_input(29, access::wishes() as f32, 0.);
    let (main, pet) = make_windows();
    if main.is_null() || pet.is_null() || !draw_panel(main, true) {
        std::process::exit(2);
    }
    if arg.as_deref() == Some("--smoke-test") {
        let f = paw_pet(350., 280., 800., 600., 1., 0, 0);
        if !display(pet, POINT { x: 10, y: 10 }, f) {
            std::process::exit(3);
        }
        for kind in (0..TOYS.len() as u8).filter(|k| *k != NONE) {
            let c = cursor_image(kind, 32, Pose::default(), (3, -3));
            if c.is_null() {
                std::process::exit(4);
            }
            DestroyCursor(c);
        }
        let mut pipe = CursorPipe::new();
        pipe.fallback = true;
        pipe.show_badge(
            POINT { x: 120, y: 120 },
            1.,
            1,
            Pose::default(),
            Pt::default(),
        );
        if pipe.badge.is_null() || IsWindowVisible(pipe.badge) == 0 {
            std::process::exit(5);
        }
        pipe.show_badge(POINT::default(), 1., NONE, Pose::default(), Pt::default());
        if IsWindowVisible(pipe.badge) != 0 {
            std::process::exit(6);
        }
        drop(pipe);
        DestroyWindow(pet);
        DestroyWindow(main);
        CloseHandle(mutex);
        return;
    }
    // If the last run and its helper were both stopped, the arrow is still a toy.
    restore_pointers();
    let taskbar = RegisterWindowMessageW(w!("TaskbarCreated"));
    if !tray(main, NIM_ADD) {
        MessageBoxW(
            main,
            w!("Could not create the notification icon. Please reopen Pawskip."),
            w!("Pawskip"),
            MB_OK,
        );
        return;
    }
    // A portable program may have moved since startup was switched on.
    if starts_with_windows() {
        write_startup();
    }
    report_startup();
    if arg.as_deref() != Some("--startup") {
        show(main);
    }
    let wheel = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: 2,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: main,
    };
    RegisterRawInputDevices(&wheel, 1, size_of::<RAWINPUTDEVICE>() as _);
    let go = CreateEventW(null(), 1, 0, null());
    let beat = CreateEventW(null(), 0, 0, null());
    if go.is_null() || beat.is_null() {
        tray(main, NIM_DELETE);
        return;
    }
    volume::listen(main);
    let (a, b) = (go as isize, beat as isize);
    std::thread::spawn(move || metronome(a, b));
    LIVE.set(Some(Live {
        pet,
        pipe: CursorPipe::new(),
        trail: Trail::default(),
    }));
    // Zero means every refresh of the display.
    let mut pace = u32::MAX;
    let mut msg = MSG::default();
    'run: loop {
        let wanted = if IsWindowVisible(main) != 0 {
            if cmd(21) != 0 && (cmd(10) != 0 || cmd(15) != 0) {
                if cmd(21) > 1 {
                    100
                } else {
                    33
                }
            } else {
                0
            }
        } else if cmd(10) != 0 {
            150
        } else if LIVE.with_borrow(|l| l.as_ref().is_some_and(|l| l.trail.cleared)) {
            // Leave the machine to the game or the video.
            66
        } else if cmd(15) != 0 {
            // Look around less often while the pet sleeps. In deep sleep the
            // mouse wakes it, and the timer is only for everything else.
            if cmd(15) > 1 {
                250
            } else {
                33
            }
        } else {
            0
        };
        if wanted != pace {
            pace = wanted;
            if pace == 0 {
                KillTimer(main, 1);
                SetEvent(go);
            } else {
                ResetEvent(go);
                // Late is fine, so Windows can join it with other wakeups.
                SetCoalescableTimer(main, 1, pace, None, if pace > 200 { 100 } else { 0 });
            }
        }
        CAP.store(cmd(23) as u32, Relaxed);
        let wake = if pace == 250 {
            QS_ALLINPUT
        } else {
            QS_ALLINPUT & !QS_RAWINPUT
        };
        let ready = MsgWaitForMultipleObjectsEx(1, &beat, INFINITE, wake, MWMO_INPUTAVAILABLE);
        let mut due = ready == WAIT_OBJECT_0 || pace == 250;
        reports();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            if msg.message == WM_QUIT {
                break 'run;
            }
            if msg.message == taskbar {
                tray(main, NIM_ADD);
            }
            if msg.message == WM_TIMER && msg.hwnd == main {
                due = true;
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if due {
            look(main);
        }
    }
    drop(LIVE.take());
    volume::stop();
    UnregisterHotKey(main, 1);
    PlaySoundW(null(), null_mut(), 0);
    tray(main, NIM_DELETE);
    DestroyWindow(pet);
    DestroyWindow(main);
    CoUninitialize();
    CloseHandle(mutex);
}
pub fn run() {
    unsafe { start() }
}
