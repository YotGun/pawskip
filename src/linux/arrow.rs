//! Hides the arrow on desktops that let nobody do so. They do let programs
//! choose the pointer theme, so there is one with an empty arrow. A helper
//! puts the real theme back when this program ends, no matter how.
use super::{cursors, files};
use std::{
    fs,
    io::{Read, Write},
    os::unix::{net::UnixStream, process::CommandExt},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};

const BLANK: &str = "pawskip-no-arrow";
/// The theme that people had before.
static REAL: Mutex<Option<(String, u32)>> = Mutex::new(None);

/// How a desktop learns about another theme.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    Sway,
    Hyprland,
    Kde,
}
impl Way {
    pub fn find() -> Option<Self> {
        if std::env::var_os("SWAYSOCK").is_some() {
            Some(Way::Sway)
        } else if hyprland().is_some() {
            Some(Way::Hyprland)
        } else {
            None
        }
    }
    /// The theme and the size in use.
    fn now(self) -> (String, u32) {
        let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let mut name = env("XCURSOR_THEME");
        let mut size = env("XCURSOR_SIZE").and_then(|v| v.parse().ok());
        match self {
            Way::Sway => {
                // The last such line in the settings wins.
                let settings = sway(9, "").unwrap_or_default();
                let config = settings["config"].as_str().unwrap_or_default();
                for line in config.lines() {
                    let words: Vec<&str> = line.split_whitespace().collect();
                    if let ["seat", _, "xcursor_theme", theme, ref rest @ ..] = words[..] {
                        name = Some(theme.trim_matches(['"', '\'']).into());
                        size = rest.first().and_then(|v| v.parse().ok()).or(size);
                    }
                }
            }
            Way::Hyprland => {
                let own = files::settings().and_then(|f| chosen(&f.join("hypr")));
                // Hyprland tells other programs here what it uses itself.
                let told = desktop_theme().filter(|t| t.0 != "default");
                let extra = env("HYPRCURSOR_SIZE").and_then(|v| v.parse().ok());
                let extra = env("HYPRCURSOR_THEME").map(|name| (name, extra));
                if let Some(best) = own.or(extra).or(told) {
                    (name, size) = (Some(best.0), best.1.or(size));
                }
            }
            Way::Kde => {
                name = kde_read("cursorTheme");
                size = kde_read("cursorSize").and_then(|v| v.parse().ok());
            }
        }
        (name.unwrap_or("default".into()), size.unwrap_or(24))
    }
    /// The theme that people chose, also while the empty one is there.
    pub fn real(self) -> (String, u32) {
        let now = self.now();
        let mut real = REAL.lock().unwrap();
        if now.0 != BLANK {
            *real = Some(now);
        }
        real.clone().unwrap_or(("default".into(), 24))
    }
    fn wear(self, theme: &str, size: u32) -> bool {
        let plain = |c: char| c.is_alphanumeric() || " ._-+".contains(c);
        if !theme.chars().all(plain) {
            return false;
        }
        match self {
            Way::Sway => {
                let line = format!("seat * xcursor_theme \"{theme}\" {size}");
                sway(0, &line).is_some_and(|v| v[0]["success"] == true)
            }
            Way::Hyprland => {
                let done = hypr(&format!("setcursor {theme} {size}")).is_some_and(|v| v == "ok");
                let option = hypr_json("getoption cursor:invisible").unwrap_or_default();
                if done && option["int"] == 0 {
                    // The pointer on screen stays the old one until it was
                    // gone for a moment. Hyprland looks twice a second.
                    hypr("keyword cursor:invisible true");
                    std::thread::sleep(Duration::from_millis(560));
                    hypr("keyword cursor:invisible false");
                }
                done
            }
            Way::Kde => kde_wear(theme, size),
        }
    }
}

/// The last `setcursor` in the settings of Hyprland.
fn chosen(folder: &std::path::Path) -> Option<(String, Option<u32>)> {
    let mut found = None;
    let mut folders = vec![folder.to_path_buf()];
    let mut files = 0;
    while let Some(folder) = folders.pop().filter(|_| files < 200) {
        for one in folder.read_dir().into_iter().flatten().flatten() {
            let path = one.path();
            if one.file_type().is_ok_and(|t| t.is_dir()) && folders.len() < 20 {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "conf") {
                files += 1;
                let text = fs::read_to_string(path).unwrap_or_default();
                found = text.lines().filter_map(chosen_here).last().or(found);
            }
        }
    }
    found
}
fn chosen_here(line: &str) -> Option<(String, Option<u32>)> {
    let line = line.split('#').next()?;
    let mut words = line.split_once("hyprctl setcursor ")?.1.split_whitespace();
    let name = words.next()?.trim_matches(['"', '\'']);
    let plain = !name.is_empty() && !name.contains('$');
    let size = words.next().and_then(|v| v.parse().ok());
    plain.then(|| (name.to_string(), size))
}
/// What programs with GTK use.
fn desktop_theme() -> Option<(String, Option<u32>)> {
    let read = |key: &str| {
        let words = ["get", "org.gnome.desktop.interface", key];
        let answer = Command::new("gsettings").args(words).output().ok()?;
        let text = String::from_utf8(answer.stdout).ok()?;
        let text = text.trim().trim_matches('\'').to_string();
        (!text.is_empty()).then_some(text)
    };
    let size = read("cursor-size").and_then(|v| v.parse().ok());
    Some((read("cursor-theme")?, size))
}

/// Asks sway something.
pub fn sway(kind: u32, text: &str) -> Option<serde_json::Value> {
    let mut line = UnixStream::connect(std::env::var_os("SWAYSOCK")?).ok()?;
    let _ = line.set_read_timeout(Some(Duration::from_millis(500)));
    let mut ask = b"i3-ipc".to_vec();
    ask.extend((text.len() as u32).to_ne_bytes());
    ask.extend(kind.to_ne_bytes());
    ask.extend(text.as_bytes());
    line.write_all(&ask).ok()?;
    let mut head = [0; 14];
    line.read_exact(&mut head).ok()?;
    let length = u32::from_ne_bytes(head[6..10].try_into().unwrap()) as usize;
    let mut answer = vec![0; length.min(1 << 24)];
    line.read_exact(&mut answer).ok()?;
    serde_json::from_slice(&answer).ok()
}
fn hyprland() -> Option<PathBuf> {
    let id = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    let new = runtime.join("hypr").join(&id).join(".socket.sock");
    let old = PathBuf::from("/tmp/hypr").join(&id).join(".socket.sock");
    [new, old].into_iter().find(|p| p.exists())
}
pub fn hypr(text: &str) -> Option<String> {
    let mut line = UnixStream::connect(hyprland()?).ok()?;
    let _ = line.set_read_timeout(Some(Duration::from_millis(500)));
    line.write_all(text.as_bytes()).ok()?;
    let mut answer = String::new();
    line.read_to_string(&mut answer).ok()?;
    Some(answer.trim().into())
}
pub fn hypr_json(text: &str) -> Option<serde_json::Value> {
    serde_json::from_str(&hypr(&format!("j/{text}"))?).ok()
}

fn kde_file() -> Option<PathBuf> {
    Some(files::settings()?.join("kcminputrc"))
}
/// People's own choice, then that of the global theme, then the system's.
fn kde_read(key: &str) -> Option<String> {
    let own = files::settings()?;
    let mut all = vec![own.clone(), own.join("kdedefaults")];
    match std::env::var_os("XDG_CONFIG_DIRS") {
        Some(more) => all.extend(std::env::split_paths(&more)),
        None => all.push("/etc/xdg".into()),
    }
    let read = |folder: PathBuf| {
        let text = fs::read_to_string(folder.join("kcminputrc")).ok()?;
        kde_value(&text, key)
    };
    all.into_iter().find_map(read)
}
fn kde_value(text: &str, key: &str) -> Option<String> {
    let mut mouse = false;
    let mut found = None;
    for line in text.lines() {
        if line.starts_with('[') {
            mouse = line.trim() == "[Mouse]";
        } else if let (true, Some((name, value))) = (mouse, line.split_once('=')) {
            if name.trim() == key {
                found = Some(value.trim().to_string());
            }
        }
    }
    found.filter(|v| !v.is_empty())
}
/// The same settings with another theme.
fn kde_changed(text: &str, theme: &str, size: u32) -> String {
    let mut out = vec!["[Mouse]".to_string()];
    out.push(format!("cursorTheme={theme}"));
    out.push(format!("cursorSize={size}"));
    let mut mouse = false;
    let mut rest = vec![];
    for line in text.lines() {
        if line.starts_with('[') {
            mouse = line.trim() == "[Mouse]";
            if mouse {
                continue;
            }
        }
        if !mouse {
            rest.push(line.to_string());
        } else if !line.starts_with("cursorTheme=") && !line.starts_with("cursorSize=") {
            out.push(line.to_string());
        }
    }
    rest.extend(out);
    rest.join("\n") + "\n"
}
/// KWin reads the theme from a file at the moment it hears of a change. The
/// file has the other theme only for that moment, so nothing is left behind
/// even when the power goes out.
fn kde_wear(theme: &str, size: u32) -> bool {
    let Some(file) = kde_file() else {
        return false;
    };
    let old = fs::read(&file).ok();
    let text = old
        .as_deref()
        .map(String::from_utf8_lossy)
        .unwrap_or_default();
    let same = Way::Kde.now() == (theme.to_string(), size);
    if !same && fs::write(&file, kde_changed(&text, theme, size)).is_err() {
        return false;
    }
    let tell = || -> zbus::Result<()> {
        let bus = zbus::blocking::Connection::session()?;
        let (path, face) = ("/KGlobalSettings", "org.kde.KGlobalSettings");
        bus.emit_signal(None::<&str>, path, face, "notifyChange", &(5i32, 0i32))?;
        // The answer comes after KWin has worked through the change. It must
        // be a call that waits in the same line, which a ping does not.
        bus.call_method(
            Some("org.kde.KWin"),
            "/KWin",
            Some("org.kde.KWin"),
            "currentDesktop",
            &(),
        )?;
        Ok(())
    };
    let done = tell();
    if !same {
        let _ = match old {
            Some(old) => fs::write(&file, old),
            None => fs::remove_file(&file),
        };
    }
    done.is_ok()
}

/// Where the theme with the empty arrow is.
fn folders() -> [Option<PathBuf>; 2] {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    [
        files::data().map(|f| f.join("icons").join(BLANK)),
        // Some libraries only look here.
        home.map(|f| f.join(".icons").join(BLANK)),
    ]
}
/// Writes the theme with the empty arrow on top of the one in use.
fn blank_theme(way: Way, real: &str) -> Option<()> {
    let apart = way == Way::Hyprland;
    let folder = folders().into_iter().nth(apart as usize)??;
    let cursors = folder.join("cursors");
    fs::create_dir_all(&cursors).ok()?;
    let mut about = String::from(
        "[Icon Theme]\nName=Pawskip\nComment=Hides the arrow while the pet is out\nHidden=true\n",
    );
    const ARROWS: [&str; 4] = ["default", "left_ptr", "arrow", "top_left_arrow"];
    if apart {
        // Hyprland mixes a theme with those it builds on by their folder
        // names, so this one has everything itself.
        for (name, file) in cursors::files(real) {
            if !ARROWS.iter().any(|a| name == *a) {
                let link = cursors.join(name);
                let _ = fs::remove_file(&link);
                let _ = std::os::unix::fs::symlink(file, link);
            }
        }
    } else {
        about += &format!("Inherits={real}\n");
    }
    fs::write(folder.join("index.theme"), about).ok()?;
    let data = cursors::nothing(&cursors::frames(real));
    for name in ARROWS {
        fs::write(cursors.join(name), &data).ok()?;
    }
    Some(())
}
pub fn remove() {
    for folder in folders().into_iter().flatten() {
        if fs::remove_dir_all(&folder).is_ok() {
            // Only where nothing else is in it.
            let _ = folder.parent().map(fs::remove_dir);
        }
    }
}

/// Runs as a second process and waits for the first one to end.
pub fn guard() {
    let mut order = String::new();
    let mut input = std::io::stdin().lock();
    let _ = input.read_to_string(&mut order);
    let mut words = order.trim_end().splitn(3, ' ');
    let way = match words.next() {
        Some("Sway") => Way::Sway,
        Some("Hyprland") => Way::Hyprland,
        Some("Kde") => Way::Kde,
        _ => return,
    };
    let size = words.next().and_then(|v| v.parse().ok()).unwrap_or(24);
    way.wear(words.next().unwrap_or("default"), size);
    if way == Way::Kde {
        super::kde::unload();
    }
}

pub struct Arrow {
    way: Option<Way>,
    guard: Option<Child>,
    /// When nobody needed it hidden any more.
    rest: Option<Instant>,
    /// When it was hidden.
    since: Option<Instant>,
    failed: bool,
}
impl Arrow {
    pub fn new(way: Option<Way>) -> Self {
        Self {
            way,
            guard: None,
            rest: None,
            since: None,
            failed: false,
        }
    }
    pub fn hiding(&self) -> bool {
        self.guard.is_some()
    }
    /// Makes sway show the same pointer once more.
    pub fn again(&self) {
        if let Some(way @ Way::Sway) = self.way {
            let (real, size) = way.real();
            let theme = if self.hiding() { BLANK } else { &real };
            // Another size, or it would see no reason to do anything.
            way.wear(theme, size + 1);
            way.wear(theme, size);
        }
    }
    /// The desktop is still busy with the other theme.
    pub fn swapping(&self) -> bool {
        let recent = |t: Instant| t.elapsed() < Duration::from_millis(1500);
        self.way == Some(Way::Hyprland) && self.since.is_some_and(recent)
    }
    /// Hides it. `bare` tells whether the empty arrow is on screen by now.
    pub fn hide(&mut self, bare: bool) {
        self.rest = None;
        let late = |t: Instant| t.elapsed() > Duration::from_secs(4);
        if self.hiding() && !bare && self.way == Some(Way::Sway) && self.since.is_some_and(late) {
            // Sway forgets the theme when it reads its settings again.
            self.since = Some(Instant::now());
            Way::Sway.wear(BLANK, Way::Sway.real().1);
        }
        let Some(way) = self.way.filter(|_| self.guard.is_none() && !self.failed) else {
            return;
        };
        let (real, size) = way.real();
        let done = blank_theme(way, &real).is_some() && self.post(way, &real, size);
        self.failed = !done;
        self.since = Some(Instant::now());
        if done && way == Way::Hyprland {
            // This takes a moment.
            std::thread::spawn(move || way.wear(BLANK, size));
        } else if done {
            self.failed = !way.wear(BLANK, size);
        }
        if self.failed {
            self.bring_back();
        }
    }
    /// Starts the helper before anything changes.
    fn post(&mut self, way: Way, real: &str, size: u32) -> bool {
        let Ok(program) = std::env::current_exe() else {
            return false;
        };
        let child = Command::new(program)
            .arg("--guard")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .process_group(0)
            .spawn();
        let Ok(mut child) = child else {
            return false;
        };
        let order = format!("{way:?} {size} {real}");
        let told = child.stdin.as_mut();
        let told = told.is_some_and(|line| line.write_all(order.as_bytes()).is_ok());
        self.guard = Some(child);
        told
    }
    /// Nobody needs it hidden now. Sway forgets the pointer of a program when
    /// the theme changes, so it waits until the empty arrow is on screen.
    pub fn rest(&mut self, bare: bool) {
        if self.guard.is_none() {
            return;
        }
        let since = *self.rest.get_or_insert_with(Instant::now);
        let ready = bare || self.way == Some(Way::Kde);
        if ready && since.elapsed() > Duration::from_millis(120) {
            self.bring_back();
        }
    }
    fn bring_back(&mut self) {
        (self.rest, self.since) = (None, None);
        if let Some(mut guard) = self.guard.take() {
            // The helper does it as soon as this line is closed.
            drop(guard.stdin.take());
            if self.way == Some(Way::Hyprland) {
                std::thread::spawn(move || guard.wait());
            } else {
                let _ = guard.wait();
            }
        }
    }
}
impl Drop for Arrow {
    fn drop(&mut self) {
        self.bring_back();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_pointer_theme_of_hyprland() {
        let line = "exec-once = hyprctl setcursor Bibata-Modern 32 # nice";
        assert_eq!(chosen_here(line), Some(("Bibata-Modern".into(), Some(32))));
        assert_eq!(chosen_here("# hyprctl setcursor x 24"), None);
        assert_eq!(chosen_here("exec = hyprctl setcursor $theme 24"), None);
        assert_eq!(chosen_here("env = XCURSOR_SIZE,24"), None);
    }
    #[test]
    fn other_settings_stay() {
        let old = "[Keyboard]\nNumLock=0\n\n[Mouse]\nXLbInptPointerAcceleration=1\n\
                   cursorTheme=Oxygen\ncursorSize=36\n[Other][Mouse]\ncursorTheme=No\n";
        assert_eq!(kde_value(old, "cursorTheme").unwrap(), "Oxygen");
        let new = kde_changed(old, "x", 48);
        assert_eq!(kde_value(&new, "cursorTheme").unwrap(), "x");
        assert_eq!(kde_value(&new, "cursorSize").unwrap(), "48");
        for line in [
            "NumLock=0",
            "XLbInptPointerAcceleration=1",
            "cursorTheme=No",
        ] {
            assert!(new.contains(line));
        }
        assert!(!new.contains("Oxygen"));
        assert_eq!(kde_value("", "cursorSize"), None);
    }
}
