//! The panel for Narrator and other assistive programs. It is one drawing
//! without real buttons, so this describes its parts. Windows turns the older
//! interface used here into UI Automation by itself.
use crate::app::{paw_input, paw_part, Part};
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::{w, BSTR, GUID, HRESULT},
    Win32::{
        Foundation::*,
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
};

/// Posted to the panel with the answer of a pressed control.
pub const PRESSED: u32 = WM_APP + 14;
const IID_IUNKNOWN: GUID = GUID::from_u128(0x00000000_0000_0000_c000_000000000046);
const IID_IDISPATCH: GUID = GUID::from_u128(0x00020400_0000_0000_c000_000000000046);
const IID_IACCESSIBLE: GUID = GUID::from_u128(0x618736e0_3c3d_11cf_810c_00aa00389b71);
const STATE_SYSTEM_INVISIBLE: u32 = 0x8000;
const STATE_SYSTEM_FOCUSABLE: u32 = 0x10_0000;
const VT_EMPTY: u16 = 0;
const VT_I4: u16 = 3;
/// The panel itself. Its controls count from one.
const SELF: i32 = 0;

#[repr(C)]
#[derive(Clone, Copy)]
struct Variant {
    kind: u16,
    reserved: [u16; 3],
    data: [usize; 2],
}
impl Variant {
    const EMPTY: Self = Self {
        kind: VT_EMPTY,
        reserved: [0; 3],
        data: [0; 2],
    };
    fn int(v: i32) -> Self {
        Self {
            kind: VT_I4,
            data: [v as u32 as usize, 0],
            ..Self::EMPTY
        }
    }
    /// The control this stands for.
    fn part(&self) -> Option<Part> {
        let id = self.id()?;
        let part = paw_part(id.checked_sub(1)? as u32);
        (part.w > 0.).then_some(part)
    }
    fn id(&self) -> Option<i32> {
        (self.kind == VT_I4).then_some(self.data[0] as i32)
    }
    fn index(&self) -> f32 {
        (self.id().unwrap_or(1) - 1) as f32
    }
}

type This = *mut c_void;
type Text = unsafe extern "system" fn(This, Variant, *mut BSTR) -> HRESULT;
type Fact = unsafe extern "system" fn(This, Variant, *mut Variant) -> HRESULT;
type Pick = unsafe extern "system" fn(This, *mut Variant) -> HRESULT;
type Put = unsafe extern "system" fn(This, Variant, BSTR) -> HRESULT;
/// The order is fixed by Windows.
#[repr(C)]
struct Table {
    query: unsafe extern "system" fn(This, *const GUID, *mut This) -> HRESULT,
    add: unsafe extern "system" fn(This) -> u32,
    release: unsafe extern "system" fn(This) -> u32,
    type_count: unsafe extern "system" fn(This, *mut u32) -> HRESULT,
    type_info: unsafe extern "system" fn(This, u32, u32, *mut This) -> HRESULT,
    ids: unsafe extern "system" fn(This, *const GUID, This, u32, u32, *mut i32) -> HRESULT,
    invoke: unsafe extern "system" fn(
        This,
        i32,
        *const GUID,
        u32,
        u16,
        This,
        This,
        This,
        *mut u32,
    ) -> HRESULT,
    parent: unsafe extern "system" fn(This, *mut This) -> HRESULT,
    count: unsafe extern "system" fn(This, *mut i32) -> HRESULT,
    child: unsafe extern "system" fn(This, Variant, *mut This) -> HRESULT,
    name: Text,
    value: Text,
    description: Text,
    role: Fact,
    state: Fact,
    help: Text,
    help_topic: unsafe extern "system" fn(This, *mut BSTR, Variant, *mut i32) -> HRESULT,
    shortcut: Text,
    focus: Pick,
    selection: Pick,
    default_action: Text,
    select: unsafe extern "system" fn(This, i32, Variant) -> HRESULT,
    location:
        unsafe extern "system" fn(This, *mut i32, *mut i32, *mut i32, *mut i32, Variant) -> HRESULT,
    navigate: unsafe extern "system" fn(This, i32, Variant, *mut Variant) -> HRESULT,
    hit: unsafe extern "system" fn(This, i32, i32, *mut Variant) -> HRESULT,
    act: unsafe extern "system" fn(This, Variant) -> HRESULT,
    put_name: Put,
    put_value: Put,
}
/// It lives as long as the program, so nobody has to count its users.
#[repr(C)]
struct Panel(&'static Table);
static PANEL: Panel = Panel(&Table {
    query,
    add: one,
    release: one,
    type_count,
    type_info,
    ids,
    invoke,
    parent,
    count,
    child,
    name,
    value,
    description: no_text,
    role,
    state,
    help: no_text,
    help_topic,
    shortcut: no_text,
    focus,
    selection,
    default_action,
    select,
    location,
    navigate,
    hit,
    act,
    put_name,
    put_value,
});

unsafe extern "system" fn query(this: This, id: *const GUID, out: *mut This) -> HRESULT {
    if out.is_null() || id.is_null() {
        return E_POINTER;
    }
    let same = |b: &GUID| {
        let a = &*id;
        (a.data1, a.data2, a.data3, a.data4) == (b.data1, b.data2, b.data3, b.data4)
    };
    let known = [IID_IUNKNOWN, IID_IDISPATCH, IID_IACCESSIBLE]
        .iter()
        .any(same);
    *out = if known { this } else { null_mut() };
    if known {
        S_OK
    } else {
        E_NOINTERFACE
    }
}
unsafe extern "system" fn one(_: This) -> u32 {
    1
}
unsafe extern "system" fn type_count(_: This, out: *mut u32) -> HRESULT {
    *out = 0;
    S_OK
}
unsafe extern "system" fn type_info(_: This, _: u32, _: u32, out: *mut This) -> HRESULT {
    *out = null_mut();
    E_NOTIMPL
}
unsafe extern "system" fn ids(
    _: This,
    _: *const GUID,
    _: This,
    _: u32,
    _: u32,
    _: *mut i32,
) -> HRESULT {
    E_NOTIMPL
}
unsafe extern "system" fn invoke(
    _: This,
    _: i32,
    _: *const GUID,
    _: u32,
    _: u16,
    _: This,
    _: This,
    _: This,
    _: *mut u32,
) -> HRESULT {
    E_NOTIMPL
}
unsafe fn window() -> HWND {
    FindWindowW(super::CLASS, null())
}
unsafe extern "system" fn parent(_: This, out: *mut This) -> HRESULT {
    *out = null_mut();
    AccessibleObjectFromWindow(window(), OBJID_WINDOW as u32, &IID_IACCESSIBLE, out)
}
fn parts() -> i32 {
    (0..).take_while(|i| paw_part(*i).w > 0.).count() as i32
}
unsafe extern "system" fn count(_: This, out: *mut i32) -> HRESULT {
    *out = parts();
    S_OK
}
unsafe extern "system" fn child(_: This, _: Variant, out: *mut This) -> HRESULT {
    *out = null_mut();
    S_FALSE
}
unsafe fn give(text: &str, out: *mut BSTR) -> HRESULT {
    let wide: Vec<u16> = text.encode_utf16().collect();
    *out = SysAllocStringLen(wide.as_ptr(), wide.len() as u32);
    S_OK
}
unsafe extern "system" fn name(_: This, who: Variant, out: *mut BSTR) -> HRESULT {
    *out = null_mut();
    if who.id() == Some(SELF) {
        return give("Pawskip", out);
    }
    let Some(part) = who.part() else {
        return E_INVALIDARG;
    };
    let text = std::slice::from_raw_parts(part.label, part.length as usize);
    give(&String::from_utf8_lossy(text), out)
}
unsafe extern "system" fn value(_: This, who: Variant, out: *mut BSTR) -> HRESULT {
    *out = null_mut();
    match who.part() {
        Some(part) if part.role == 3 => give(&part.value.to_string(), out),
        _ => S_FALSE,
    }
}
unsafe extern "system" fn no_text(_: This, _: Variant, out: *mut BSTR) -> HRESULT {
    *out = null_mut();
    S_FALSE
}
unsafe extern "system" fn role(_: This, who: Variant, out: *mut Variant) -> HRESULT {
    let role = if who.id() == Some(SELF) {
        ROLE_SYSTEM_PANE
    } else {
        match who.part() {
            Some(part) => match part.role {
                1 => ROLE_SYSTEM_RADIOBUTTON,
                2 => ROLE_SYSTEM_CHECKBUTTON,
                3 => ROLE_SYSTEM_SLIDER,
                _ => ROLE_SYSTEM_PUSHBUTTON,
            },
            None => {
                *out = Variant::EMPTY;
                return E_INVALIDARG;
            }
        }
    };
    *out = Variant::int(role as i32);
    S_OK
}
unsafe extern "system" fn state(_: This, who: Variant, out: *mut Variant) -> HRESULT {
    let mut state = STATE_SYSTEM_FOCUSABLE;
    if IsWindowVisible(window()) == 0 {
        state |= STATE_SYSTEM_INVISIBLE;
    }
    if who.id() != Some(SELF) {
        let Some(part) = who.part() else {
            *out = Variant::EMPTY;
            return E_INVALIDARG;
        };
        if part.on != 0 && matches!(part.role, 1 | 2) {
            state |= STATE_SYSTEM_CHECKED;
        }
        if focused() == who.id() {
            state |= STATE_SYSTEM_FOCUSED;
        }
    }
    *out = Variant::int(state as i32);
    S_OK
}
unsafe extern "system" fn help_topic(
    _: This,
    file: *mut BSTR,
    _: Variant,
    topic: *mut i32,
) -> HRESULT {
    *file = null_mut();
    *topic = 0;
    S_FALSE
}
unsafe fn focused() -> Option<i32> {
    let at = super::cmd(28);
    (at >= 0 && GetForegroundWindow() == window()).then_some(at + 1)
}
unsafe extern "system" fn focus(_: This, out: *mut Variant) -> HRESULT {
    *out = match focused() {
        Some(id) => Variant::int(id),
        None if GetForegroundWindow() == window() => Variant::int(SELF),
        None => Variant::EMPTY,
    };
    S_OK
}
unsafe extern "system" fn selection(_: This, out: *mut Variant) -> HRESULT {
    *out = Variant::EMPTY;
    S_FALSE
}
unsafe extern "system" fn default_action(_: This, who: Variant, out: *mut BSTR) -> HRESULT {
    *out = null_mut();
    match who.part() {
        Some(part) if part.role != 3 => give("Press", out),
        _ => S_FALSE,
    }
}
unsafe extern "system" fn select(_: This, how: i32, who: Variant) -> HRESULT {
    if how as u32 & SELFLAG_TAKEFOCUS != 0 && who.part().is_some() {
        paw_input(27, who.index(), 0.);
        tell_focus(window());
        return S_OK;
    }
    E_INVALIDARG
}
unsafe extern "system" fn location(
    _: This,
    x: *mut i32,
    y: *mut i32,
    w: *mut i32,
    h: *mut i32,
    who: Variant,
) -> HRESULT {
    let mut r = RECT::default();
    GetWindowRect(window(), &mut r);
    let mut at = [r.left, r.top, r.right - r.left, r.bottom - r.top];
    if who.id() != Some(SELF) {
        let Some(p) = who.part() else {
            return E_INVALIDARG;
        };
        let scale = super::panel_scale(window());
        let px = |v: f32| (v * scale).round() as i32;
        at = [r.left + px(p.x), r.top + px(p.y), px(p.w), px(p.h)];
    }
    (*x, *y, *w, *h) = (at[0], at[1], at[2], at[3]);
    S_OK
}
unsafe extern "system" fn navigate(_: This, _: i32, _: Variant, out: *mut Variant) -> HRESULT {
    *out = Variant::EMPTY;
    S_FALSE
}
unsafe extern "system" fn hit(_: This, x: i32, y: i32, out: *mut Variant) -> HRESULT {
    let mut r = RECT::default();
    GetWindowRect(window(), &mut r);
    if x < r.left || y < r.top || x >= r.right || y >= r.bottom {
        *out = Variant::EMPTY;
        return S_FALSE;
    }
    let scale = super::panel_scale(window());
    let (x, y) = ((x - r.left) as f32 / scale, (y - r.top) as f32 / scale);
    let inside = |p: &Part| x >= p.x && y >= p.y && x < p.x + p.w && y < p.y + p.h;
    let at = (0..parts()).find(|i| inside(&paw_part(*i as u32)));
    *out = Variant::int(at.map_or(SELF, |i| i + 1));
    S_OK
}
unsafe extern "system" fn act(_: This, who: Variant) -> HRESULT {
    match who.part() {
        Some(part) if part.role != 3 => {
            let action = paw_input(25, who.index(), 0.);
            tell_focus(window());
            PostMessageW(window(), PRESSED, action as WPARAM, 0);
            S_OK
        }
        _ => DISP_E_MEMBERNOTFOUND,
    }
}
unsafe extern "system" fn put_name(_: This, _: Variant, _: BSTR) -> HRESULT {
    E_NOTIMPL
}
unsafe extern "system" fn put_value(_: This, who: Variant, text: BSTR) -> HRESULT {
    let Some(part) = who.part().filter(|p| p.role == 3) else {
        return DISP_E_MEMBERNOTFOUND;
    };
    let wide = std::slice::from_raw_parts(text, SysStringLen(text) as usize);
    let Ok(goal) = String::from_utf16_lossy(wide).trim().parse::<i32>() else {
        return E_INVALIDARG;
    };
    let way = (goal - part.value).signum();
    let mut now = part.value;
    while way != 0 && (goal - now) * way > 0 {
        paw_input(26, who.index(), way as f32);
        let next = who.part().map_or(now, |p| p.value);
        if next == now {
            break;
        }
        now = next;
    }
    tell_change(window());
    S_OK
}

/// Answers WM_GETOBJECT.
pub unsafe fn object(w: WPARAM) -> LRESULT {
    LresultFromObject(&IID_IACCESSIBLE, w, &PANEL as *const Panel as *mut c_void)
}
/// The keyboard went to another control.
pub unsafe fn tell_focus(hwnd: HWND) {
    if let Some(id) = focused() {
        NotifyWinEvent(EVENT_OBJECT_FOCUS, hwnd, OBJID_CLIENT, id);
    }
}
/// A control was used. Another page may even bring other controls.
pub unsafe fn tell_change(hwnd: HWND) {
    if let Some(id) = focused() {
        NotifyWinEvent(EVENT_OBJECT_STATECHANGE, hwnd, OBJID_CLIENT, id);
        NotifyWinEvent(EVENT_OBJECT_VALUECHANGE, hwnd, OBJID_CLIENT, id);
    }
    NotifyWinEvent(EVENT_OBJECT_REORDER, hwnd, OBJID_CLIENT, SELF);
}

/// Contrast themes, dark mode and the wish for fewer animations.
pub unsafe fn wishes() -> i32 {
    let mut contrast = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as _,
        ..Default::default()
    };
    let ok = SystemParametersInfoW(
        SPI_GETHIGHCONTRAST,
        contrast.cbSize,
        &mut contrast as *mut _ as _,
        0,
    );
    let bold = ok != 0 && contrast.dwFlags & HCF_HIGHCONTRASTON != 0;
    let mut moves: i32 = 1;
    SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut moves as *mut _ as _, 0);
    let dark = if bold {
        // Contrast themes bring their own colors.
        use windows_sys::Win32::Graphics::Gdi::{GetSysColor, COLOR_WINDOW};
        let c = GetSysColor(COLOR_WINDOW);
        (c & 255) + (c >> 8 & 255) + (c >> 16 & 255) < 384
    } else {
        super::number(
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
        ) == Some(0)
    };
    (moves == 0) as i32 | (dark as i32) << 1 | (bold as i32) << 2
}
