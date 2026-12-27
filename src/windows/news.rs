//! Asks GitHub for the latest version. It only runs when someone presses the
//! button, and sends nothing but the request itself.
use std::ptr::{null, null_mut};
use windows_sys::{
    core::w,
    Win32::{Foundation::*, Networking::WinHttp::*, UI::WindowsAndMessaging::*},
};

/// Posted with a boxed answer, which is empty after a failure.
pub const ARRIVED: u32 = WM_APP + 17;

pub fn check(main: HWND) {
    let main = main as isize;
    std::thread::spawn(move || unsafe {
        let path = w!("/repos/YotGun/pawskip/releases/latest");
        let answer = Box::into_raw(Box::new(fetch(path).unwrap_or_default()));
        if PostMessageW(main as HWND, ARRIVED, answer as WPARAM, 0) == 0 {
            drop(Box::from_raw(answer));
        }
    });
}
/// Closes a handle when it goes out of scope.
struct Net(*mut std::ffi::c_void);
impl Net {
    fn new(h: *mut std::ffi::c_void) -> Option<Self> {
        (!h.is_null()).then_some(Self(h))
    }
}
impl Drop for Net {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}
unsafe fn fetch(path: *const u16) -> Option<Vec<u8>> {
    let session = Net::new(WinHttpOpen(
        w!("Pawskip"),
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        null(),
        null(),
        0,
    ))?;
    WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 10_000);
    let host = Net::new(WinHttpConnect(session.0, w!("api.github.com"), 443, 0))?;
    let request = Net::new(WinHttpOpenRequest(
        host.0,
        w!("GET"),
        path,
        null(),
        null(),
        null(),
        WINHTTP_FLAG_SECURE,
    ))?;
    if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0
        || WinHttpReceiveResponse(request.0, null_mut()) == 0
    {
        return None;
    }
    let mut all = vec![];
    let mut part = [0u8; 8192];
    loop {
        let mut got = 0;
        if WinHttpReadData(
            request.0,
            part.as_mut_ptr() as _,
            part.len() as u32,
            &mut got,
        ) == 0
        {
            return None;
        }
        if got == 0 {
            return Some(all);
        }
        all.extend_from_slice(&part[..got as usize]);
        if all.len() > 1 << 20 {
            return Some(all);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "needs the internet"]
    fn github_answers() {
        let answer = unsafe { fetch(w!("/repos/microsoft/terminal/releases/latest")) }.unwrap();
        assert!(String::from_utf8_lossy(&answer).contains("tag_name"));
    }
}
