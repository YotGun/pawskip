#![cfg_attr(windows, windows_subsystem = "windows")]
mod app;
mod coat;
mod dog;
mod draw;
mod figure;
#[cfg(test)]
mod icons;
#[cfg(target_os = "linux")]
mod linux;
mod model;
mod pet;
#[cfg(test)]
mod preview;
mod rig;

mod toys;
mod ui;
mod watch;
mod wear;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "macos")]
extern "C" {
    fn paw_run();
}
fn main() {
    #[cfg(target_os = "macos")]
    unsafe {
        paw_run()
    }
    #[cfg(windows)]
    windows::run();
    #[cfg(target_os = "linux")]
    linux::run();
}
