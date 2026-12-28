//! Everything Pawskip leaves on the computer: one lock, one entry in the menu
//! of programs with its icon, and the start at login if someone wants that.
use super::{Line, Word};
use crate::app::paw_input;
use rustix::{
    fs::{flock, FlockOperation},
    process::getuid,
};
use std::{
    env,
    fs::{self, File},
    io::{Read, Write},
    os::unix::{
        fs::{DirBuilderExt, MetadataExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    time::Duration,
};

pub const NAME: &str = "io.github.yotgun.pawskip";
pub const ICON: &[u8] = include_bytes!("../../assets/Pawskip.png");

/// A folder of this user that a restart empties.
pub fn runtime() -> Option<PathBuf> {
    let given = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    if let Some(folder) = given.filter(|p| p.is_absolute() && p.is_dir()) {
        return Some(folder);
    }
    let own = getuid().as_raw();
    let folder = env::temp_dir().join(format!("pawskip-{own}"));
    let _ = fs::DirBuilder::new().mode(0o700).create(&folder);
    // Somebody else may have made it first.
    let info = fs::symlink_metadata(&folder).ok()?;
    (info.is_dir() && info.uid() == own && info.mode() & 0o077 == 0).then_some(folder)
}
fn lock() -> Option<Option<File>> {
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(runtime()?.join("pawskip.lock"))
        .ok()?;
    let own = flock(&file, FlockOperation::NonBlockingLockExclusive).is_ok();
    Some(own.then_some(file))
}

/// Held by the only running copy.
pub struct Only {
    _lock: Option<File>,
}
impl Only {
    pub fn new(line: Line) -> Option<Self> {
        let lock = match lock() {
            Some(None) => return None,
            Some(own) => own,
            // Without a folder for it there is no way to find another copy.
            None => return Some(Self { _lock: None }),
        };
        let path = runtime()?.join("pawskip.sock");
        let _ = fs::remove_file(&path);
        if let Ok(door) = UnixListener::bind(&path) {
            std::thread::spawn(move || {
                for visit in door.incoming().flatten() {
                    let _ = visit.set_read_timeout(Some(Duration::from_secs(1)));
                    let mut text = String::new();
                    let _ = visit.take(16).read_to_string(&mut text);
                    match text.as_str() {
                        "show" => line.say(Word::Show),
                        "quit" => line.say(Word::Quit),
                        "pause" => line.say(Word::Pause),
                        _ => {}
                    }
                }
            });
        }
        Some(Self { _lock: lock })
    }
}
/// Says something to the running copy.
pub fn tell(text: &str) {
    if let Some(path) = runtime().map(|p| p.join("pawskip.sock")) {
        if let Ok(mut door) = UnixStream::connect(path) {
            let _ = door.write_all(text.as_bytes());
        }
    }
}
/// Waits until no copy is running.
pub fn gone() -> bool {
    for _ in 0..50 {
        if !matches!(lock(), Some(None)) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

fn home(variable: &str, usual: &str) -> Option<PathBuf> {
    match env::var_os(variable).map(PathBuf::from) {
        Some(folder) if folder.is_absolute() => Some(folder),
        _ => Some(PathBuf::from(env::var_os("HOME")?).join(usual)),
    }
}
/// Where programs of this user keep data and settings.
pub fn data() -> Option<PathBuf> {
    home("XDG_DATA_HOME", ".local/share")
}
pub fn settings() -> Option<PathBuf> {
    home("XDG_CONFIG_HOME", ".config")
}
/// The question about the mouse comes only once.
fn answer_file() -> Option<PathBuf> {
    Some(settings()?.join("Pawskip/asked-about-mouse"))
}
pub fn answered() -> bool {
    answer_file().is_some_and(|f| f.exists())
}
pub fn answer() {
    write(answer_file(), b"");
}
fn startup_file() -> Option<PathBuf> {
    Some(settings()?.join(format!("autostart/{NAME}.desktop")))
}
fn menu_file() -> Option<PathBuf> {
    Some(data()?.join(format!("applications/{NAME}.desktop")))
}
fn icon_file() -> Option<PathBuf> {
    let folder = data()?;
    Some(folder.join(format!("icons/hicolor/256x256/apps/{NAME}.png")))
}

/// A path as the entry of a menu has to spell it.
fn quoted(path: &Path) -> Option<String> {
    let mut out = String::from("\"");
    for c in path.to_str()?.chars() {
        match c {
            // Once for the command and once more for the file.
            '"' | '`' | '$' => out.extend(["\\\\", &c.to_string()]),
            '\\' => out.push_str("\\\\\\\\"),
            '%' => out.push_str("%%"),
            c if c.is_control() => return None,
            c => out.push(c),
        }
    }
    out.push('"');
    Some(out)
}
fn program() -> Option<PathBuf> {
    env::current_exe().ok()
}
fn entry(startup: bool) -> Option<String> {
    let exe = quoted(&program()?)?;
    let (extra, end) = if startup {
        (" --startup", "X-GNOME-Autostart-enabled=true\n")
    } else {
        (
            "",
            // KWin lets only programs with the last line look at the pointer.
            "Categories=Utility;Amusement;\nKeywords=pet;cat;dog;bunny;cursor;\n\
             X-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2\n",
        )
    };
    Some(format!(
        "[Desktop Entry]\nType=Application\nName=Pawskip\n\
         Comment=A small pet that chases your pointer\n\
         Exec={exe}{extra}\nIcon={NAME}\nTerminal=false\n\
         StartupNotify=false\nStartupWMClass={NAME}\n{end}"
    ))
}
fn write(file: Option<PathBuf>, data: &[u8]) {
    let Some(file) = file else {
        return;
    };
    if fs::read(&file).is_ok_and(|old| old == data) {
        return;
    }
    let _ = file.parent().map(fs::create_dir_all);
    let _ = fs::write(file, data);
}

/// Desktops switch an entry off with one of these lines instead of deleting it.
fn enabled(text: &str) -> bool {
    !text.lines().any(|line| {
        let line = line.replace(' ', "").to_ascii_lowercase();
        line == "hidden=true" || line == "x-gnome-autostart-enabled=false"
    })
}
fn starts() -> bool {
    startup_file()
        .and_then(|file| fs::read_to_string(file).ok())
        .is_some_and(|text| enabled(&text))
}
pub fn set_startup(on: bool) {
    if on {
        if let Some(text) = entry(true) {
            write(startup_file(), text.as_bytes());
        }
    } else if let Some(file) = startup_file() {
        let _ = fs::remove_file(file);
    }
}
pub fn report_startup() {
    paw_input(18, starts() as i32 as f32, 0.);
}
/// Puts Pawskip into the menu of programs and follows the program when it
/// moves. A package brings its own entry.
pub fn settle() {
    if starts() {
        set_startup(true);
    }
    if program().is_some_and(|p| p.starts_with("/usr") || p.starts_with("/nix")) {
        return;
    }
    if let Some(text) = entry(false) {
        write(icon_file(), ICON);
        write(menu_file(), text.as_bytes());
    }
}
pub fn remove() {
    for file in [startup_file(), menu_file(), icon_file(), answer_file()] {
        if let Some(file) = file {
            let _ = fs::remove_file(file);
        }
    }
    if let Some(folder) = runtime() {
        for name in [
            "pawskip.sock",
            "pawskip.lock",
            "pawskip-shell.sock",
            "pawskip-pages",
            "pawskip-kwin.js",
        ] {
            let _ = fs::remove_file(folder.join(name));
        }
    }
}

/// Whether the computer runs on its battery.
pub fn on_battery() -> bool {
    battery(Path::new("/sys/class/power_supply"))
}
fn battery(folder: &Path) -> bool {
    let Ok(all) = folder.read_dir() else {
        return false;
    };
    let (mut plugged, mut draining) = (false, false);
    for supply in all.flatten() {
        let read = |name: &str| {
            let text = fs::read_to_string(supply.path().join(name)).unwrap_or_default();
            text.trim().to_string()
        };
        // Batteries of a mouse or a headset say nothing about the computer.
        if read("scope") == "Device" {
            continue;
        }
        if read("type") == "Battery" {
            draining |= read("status") == "Discharging";
        } else {
            plugged |= read("online") == "1";
        }
    }
    draining && !plugged
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_survive_the_menu() {
        let plain = quoted(Path::new("/home/me/My Apps/pawskip")).unwrap();
        assert_eq!(plain, "\"/home/me/My Apps/pawskip\"");
        let odd = quoted(Path::new("/a%b$c\"d\\e")).unwrap();
        assert_eq!(odd, "\"/a%%b\\\\$c\\\\\"d\\\\\\\\e\"");
        assert!(quoted(Path::new("/a\nb")).is_none());
    }
    #[test]
    fn desktops_can_switch_it_off() {
        assert!(enabled(&entry(true).unwrap()));
        assert!(!enabled("[Desktop Entry]\nHidden=true\n"));
        assert!(!enabled("X-GNOME-Autostart-enabled = false"));
    }
    #[test]
    fn power() {
        let root = env::temp_dir().join(format!("pawskip-power-{}", std::process::id()));
        let put = |supply: &str, file: &str, text: &str| {
            fs::create_dir_all(root.join(supply)).unwrap();
            fs::write(root.join(supply).join(file), text).unwrap();
        };
        assert!(!battery(&root));
        put("mouse", "type", "Battery\n");
        put("mouse", "scope", "Device\n");
        put("mouse", "status", "Discharging\n");
        assert!(!battery(&root));
        put("BAT0", "type", "Battery\n");
        put("BAT0", "status", "Discharging\n");
        assert!(battery(&root));
        put("AC", "type", "Mains\n");
        put("AC", "online", "1\n");
        assert!(!battery(&root));
        fs::remove_dir_all(root).unwrap();
    }
}
