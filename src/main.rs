#![cfg_attr(windows, windows_subsystem = "windows")]
mod app;
mod coat;
mod draw;
mod figure;
#[cfg(test)]
mod icons;
mod model;
mod pet;
#[cfg(test)]
mod preview;
mod rig;
mod sound;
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
}
