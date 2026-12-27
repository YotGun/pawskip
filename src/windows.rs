use crate::{
    app::*,
    model::Pt,
    toys::Pose,
    ui::{H, W},
    watch,
};
use std::{
    cell::RefCell,
    io::{Read, Write},
    mem::size_of,
    process::{Child, Command, Stdio},
    ptr::{null, null_mut},
    sync::atomic::{AtomicU32, Ordering::Relaxed},
    time::{Duration, Instant},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{
            LibraryLoader::GetModuleHandleW, Power::*, Registry::*,
            SystemInformation::GetTickCount, Threading::*,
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

unsafe fn centered_arrow() -> bool {
    let mut info = ICONINFO::default();
    if GetIconInfo(LoadCursorW(null_mut(), IDC_ARROW), &mut info) == 0 {
        return false;
    }
    if !info.hbmColor.is_null() {
        DeleteObject(info.hbmColor);
    }
    if !info.hbmMask.is_null() {
        DeleteObject(info.hbmMask);
    }
    // A compatibility layer can accept SetSystemCursor and leave the arrow
    // untouched. Normal arrows have a hotspot at or very near the top left.
    info.xHotspot >= 7 && info.yHotspot >= 7
}

unsafe fn restore(original: &mut HCURSOR) {
    if !original.is_null() {
        if SetSystemCursor(*original, OCR_NORMAL) == 0 {
            SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), 0);
        }
        *original = null_mut();
    }
}

// The helper owns the temporary arrow. Its pipe closes even if the UI process
// crashes, so normal exit and unexpected exit use the same restoration path.
unsafe fn cursor_owner() {
    let mut pipe = std::io::stdin().lock();
    let mut request = Packet::default();
    let mut shown = [5u8; 2];
    let mut original: HCURSOR = null_mut();
    while pipe.read_exact(&mut request).is_ok() {
        let [kind, diameter, x, y, ref pose @ ..] = request;
        let mut look = [0; Pose::SIZE];
        look.copy_from_slice(pose);
        if kind >= 5 {
            shown = [5; 2];
            restore(&mut original);
            continue;
        }
        let first = original.is_null();
        if first {
            original = CopyIcon(LoadCursorW(null_mut(), IDC_ARROW));
        }
        if original.is_null() {
            break;
        }
        let custom = cursor_image(
            kind,
            diameter.clamp(24, 128),
            Pose::unpack(look),
            (x as i8, y as i8),
        );
        if custom.is_null() || SetSystemCursor(custom, OCR_NORMAL) == 0 {
            if first {
                DestroyCursor(original);
                original = null_mut();
            }
            break;
        }
        // Checking once per toy is enough. Later pictures only animate it.
        if shown != [kind, diameter] && (x, y) == (0, 0) {
            if !centered_arrow() {
                break;
            }
            shown = [kind, diameter];
        }
    }
    restore(&mut original);
}

/// Toy, size, distance from the click point and pose.
type Packet = [u8; 4 + Pose::SIZE];
struct CursorPipe {
    worker: Option<Child>,
    last: Packet,
    sent: Instant,
    drawn: Option<(u8, u32, Pose)>,
    fallback: bool,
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
            badge: null_mut(),
        }
    }
    fn update(&mut self, kind: u8, size: u8, pose: Pose, push: Pt) {
        if self.fallback {
            return;
        }
        if self
            .worker
            .as_mut()
            .is_some_and(|w| !matches!(w.try_wait(), Ok(None)))
        {
            self.worker = None;
            self.fallback = true;
            return;
        }
        let mut packet = IDLE;
        if kind != 5 {
            let far = |v: f32| (v * size as f32 / 32.).round() as i8 as u8;
            packet[..4].copy_from_slice(&[kind, size, far(push.0), far(push.1)]);
            packet[4..].copy_from_slice(&pose.pack());
        }
        // The system pointer changes at most thirty times a second. Its
        // position still follows the mouse without any delay.
        let same = self.last[..2] == packet[..2];
        if self.last == packet || (same && self.sent.elapsed() < Duration::from_millis(32)) {
            return;
        }
        self.sent = Instant::now();
        if self.worker.is_none() {
            self.worker = std::env::current_exe().ok().and_then(|exe| {
                Command::new(exe)
                    .arg("--cursor")
                    .stdin(Stdio::piped())
                    .spawn()
                    .ok()
            });
        }
        if self
            .worker
            .as_mut()
            .and_then(|child| child.stdin.as_mut())
            .is_some_and(|pipe| pipe.write_all(&packet).is_ok())
        {
            self.last = packet;
        } else {
            self.fallback = true;
        }
    }
    unsafe fn show_badge(&mut self, m: POINT, scale: f32, kind: u8, pose: Pose, push: Pt) {
        if !self.fallback {
            return;
        }
        if kind == 5 {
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
        if let Some(mut child) = self.worker.take() {
            drop(child.stdin.take());
            let _ = child.wait();
        }
    }
}

const IDLE: Packet = {
    let mut p = [0; 4 + Pose::SIZE];
    p[0] = 5;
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
            }
            VK_SPACE | VK_RETURN => close(hwnd, cmd(5)),
            VK_LEFT | VK_DOWN => {
                cmd(6);
            }
            VK_RIGHT | VK_UP => {
                cmd(7);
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
    if wheel.usButtonFlags as u32 & RI_MOUSE_WHEEL != 0 {
        // One notch is 120, which feels like 40 points.
        paw_input(19, 0., wheel.usButtonData as i16 as f32 / 3.);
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
}
/// The most looks a second, or zero for every refresh.
static CAP: AtomicU32 = AtomicU32::new(0);
/// How far the mouse itself moved since the pointer last did.
static NUDGED: AtomicU32 = AtomicU32::new(0);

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
            }
        }
    });
}

/// Some games keep the pointer on and give it an empty picture.
unsafe fn blank(cursor: HCURSOR) -> bool {
    let mut info = ICONINFO::default();
    if GetIconInfo(cursor, &mut info) == 0 {
        return false;
    }
    let read = |bmp: HBITMAP| {
        let mut size = BITMAP::default();
        if GetObjectW(bmp as _, size_of::<BITMAP>() as _, &mut size as *mut _ as _) == 0 {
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
    let mask = read(info.hbmMask);
    // The mask keeps the screen where it is white. Without a color picture its
    // lower half holds the ink.
    let empty = if info.hbmColor.is_null() {
        let (keep, ink) = mask.split_at(mask.len() / 2);
        keep.iter().all(|p| p & 0xffffff != 0) && ink.iter().all(|p| p & 0xffffff == 0)
    } else {
        read(info.hbmColor).iter().all(|p| *p == 0) && mask.iter().all(|p| p & 0xffffff != 0)
    };
    for bmp in [info.hbmMask, info.hbmColor] {
        if !bmp.is_null() {
            DeleteObject(bmp as _);
        }
    }
    empty && !mask.is_empty()
}

/// A window without a frame that covers the whole display, or a pointer that
/// is fenced in. Nobody loses a pet over typing there.
unsafe fn plays(screen: &RECT) -> bool {
    let mut fence = RECT::default();
    let (w, h) = (
        GetSystemMetrics(SM_CXVIRTUALSCREEN),
        GetSystemMetrics(SM_CYVIRTUALSCREEN),
    );
    if GetClipCursor(&mut fence) != 0
        && (fence.right - fence.left < w || fence.bottom - fence.top < h)
    {
        return true;
    }
    let front = GetForegroundWindow();
    let mut r = RECT::default();
    if front.is_null() || GetWindowRect(front, &mut r) == 0 {
        return false;
    }
    let mut name = [0u16; 16];
    let len = GetClassNameW(front, name.as_mut_ptr(), 16).max(0) as usize;
    let name = String::from_utf16_lossy(&name[..len]);
    let framed = GetWindowLongW(front, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION;
    !framed
        && name != "Progman"
        && name != "WorkerW"
        && r.left <= screen.left
        && r.top <= screen.top
        && r.right >= screen.right
        && r.bottom >= screen.bottom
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
    let size = GetSystemMetricsForDpi(SM_CXCURSOR, dx).clamp(24, 128) as u8;
    let kind = if pause { 5 } else { cmd(11) as u8 };
    let (pose, push) = toy_pose();
    // The toy rests while a game has the pointer.
    if !trail.cleared || pause || over {
        pipe.update(kind, size, pose, push);
    }
    let arrow = cursor.hCursor == LoadCursorW(null_mut(), IDC_ARROW);
    let text = cursor.hCursor == LoadCursorW(null_mut(), IDC_IBEAM);
    // Links, resizing, moving, waiting and denied drops keep the exact system
    // pointer. Crosshairs and capture tools clear the pet instead.
    let known = text
        || [
            IDC_HAND,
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
    for key in [VK_VOLUME_UP, VK_VOLUME_DOWN, VK_VOLUME_MUTE] {
        if GetAsyncKeyState(key as i32) != 0 {
            cmd(20);
        }
    }
    if moved || held {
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
    let mut flags = 0;
    let mut set = |bit: u32, on: bool| flags |= if on { bit } else { 0 };
    set(watch::MOVED, moved);
    set(watch::HELD, held);
    set(watch::ARROW, arrow);
    set(watch::KNOWN, known);
    set(watch::CROSS, cross);
    set(watch::BUSY, busy);
    set(watch::AWAY, over || pause);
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
    if visible {
        trail.walking = now;
    } else {
        // The last input being newer than the mouse means a key.
        let mut last = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as _,
            dwTime: 0,
        };
        let keyed = GetLastInputInfo(&mut last) != 0
            && last.dwTime.wrapping_sub(trail.moved) as i32 > 40
            && now.wrapping_sub(last.dwTime) < 1000;
        // Walking keys stay down, letters do not.
        if !b"WASD".iter().any(|k| GetAsyncKeyState(*k as i32) < 0) {
            trail.walking = now;
        }
        let walking = now.wrapping_sub(trail.walking) > 600;
        set(watch::KEYED, keyed);
        // A mouse that moves without the pointer means that it is locked. A
        // desk that shakes a little does not.
        let locked = now.wrapping_sub(trail.free) > 100 && NUDGED.load(Relaxed) > 40;
        set(watch::GAME, locked || walking || plays(&info.rcMonitor));
    }
    let answer = paw_watch(now, flags);
    let clear = answer & watch::CLEAR != 0;
    let badge = if valid && arrow && !over { kind } else { 5 };
    pipe.show_badge(m, scale, badge, pose, push);
    trail.cleared = answer & watch::SHOW == 0;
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
        clear as i32 | (busy as i32) << 1,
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

unsafe fn start() {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let arg = std::env::args().nth(1);
    if arg.as_deref() == Some("--cursor") {
        cursor_owner();
        return;
    }
    let mutex = CreateMutexW(null(), 0, w!("Local\\Pawskip-0.1"));
    if GetLastError() == ERROR_ALREADY_EXISTS {
        let hwnd = FindWindowW(CLASS, null());
        if !hwnd.is_null() && arg.as_deref() != Some("--startup") {
            PostMessageW(hwnd, SHOW, 0, 0);
        }
        if !mutex.is_null() {
            CloseHandle(mutex);
        }
        return;
    }
    let (main, pet) = make_windows();
    if main.is_null() || pet.is_null() || !draw_panel(main, true) {
        std::process::exit(2);
    }
    if arg.as_deref() == Some("--smoke-test") {
        let f = paw_pet(350., 280., 800., 600., 1., 0, 0);
        if !display(pet, POINT { x: 10, y: 10 }, f) {
            std::process::exit(3);
        }
        for kind in 0..5 {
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
        pipe.show_badge(POINT::default(), 1., 5, Pose::default(), Pt::default());
        if IsWindowVisible(pipe.badge) != 0 {
            std::process::exit(6);
        }
        drop(pipe);
        DestroyWindow(pet);
        DestroyWindow(main);
        CloseHandle(mutex);
        return;
    }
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
    tray(main, NIM_DELETE);
    DestroyWindow(pet);
    DestroyWindow(main);
    CloseHandle(mutex);
}
pub fn run() {
    unsafe { start() }
}
