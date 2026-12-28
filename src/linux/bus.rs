//! What the desktop says on D-Bus: its colors, its wish for less motion, the
//! lock screen and the saving of energy. Every part may be missing.
use super::{Line, Word};
use std::process::{Command, Stdio};
use zbus::{
    blocking::{Connection, MessageIterator, Proxy},
    zvariant::{OwnedValue, Value},
    MatchRule,
};

pub fn listen(line: Line) {
    let run = |name: &str, line: &Line, work: fn(&Line) -> zbus::Result<()>| {
        let line = line.clone();
        let _ = std::thread::Builder::new()
            .name(name.into())
            .spawn(move || work(&line));
    };
    run("wishes", &line, wishes);
    run("energy", &line, energy);
    run("lock", &line, lock);
    run("session", &line, session);
}

/// The number, switch or text inside, however often it is wrapped.
fn plain(value: &Value) -> f64 {
    match value {
        Value::Value(inner) => plain(inner),
        Value::Bool(v) => *v as u8 as f64,
        Value::U32(v) => *v as f64,
        Value::I32(v) => *v as f64,
        Value::F64(v) => *v,
        Value::Str(v) => v.parse().unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}
fn wishes(line: &Line) -> zbus::Result<()> {
    let bus = Connection::session()?;
    let portal = Proxy::new(
        &bus,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings",
    )?;
    let changes = portal.receive_signal("SettingChanged")?;
    let look = || {
        let read = |space: &str, key: &str| -> f64 {
            let value: Result<OwnedValue, _> = portal.call("Read", &(space, key));
            value.map_or(f64::NAN, |v| plain(&v))
        };
        let (own, gnome) = ("org.freedesktop.appearance", "org.gnome.desktop.interface");
        let still = read(own, "reduced-motion") == 1.
            || read(gnome, "enable-animations") == 0.
            || read("org.kde.kdeglobals.KDE", "AnimationDurationFactor") == 0.;
        let dark = read(own, "color-scheme") == 1.;
        let contrast = read(own, "contrast") == 1.
            || read("org.gnome.desktop.a11y.interface", "high-contrast") == 1.;
        still as u8 | (dark as u8) << 1 | (contrast as u8) << 2
    };
    let mut last = look();
    line.say(Word::Wishes(last));
    for _ in changes {
        let now = look();
        if now != last {
            last = now;
            line.say(Word::Wishes(now));
        }
    }
    Ok(())
}
fn energy(line: &Line) -> zbus::Result<()> {
    let bus = Connection::system()?;
    for name in [
        "org.freedesktop.UPower.PowerProfiles",
        "net.hadess.PowerProfiles",
    ] {
        let path = format!("/{}", name.replace('.', "/"));
        let service = Proxy::new(&bus, name, path, name)?;
        let Ok(now) = service.get_property::<String>("ActiveProfile") else {
            continue;
        };
        line.say(Word::Saver(now == "power-saver"));
        for change in service.receive_property_changed::<String>("ActiveProfile") {
            line.say(Word::Saver(change.get()? == "power-saver"));
        }
        break;
    }
    Ok(())
}
/// Every desktop has its own lock screen, but they all announce it like this.
fn lock(line: &Line) -> zbus::Result<()> {
    let bus = Connection::session()?;
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .member("ActiveChanged")?
        .build();
    for message in MessageIterator::for_match_rule(rule, &bus, None)? {
        let message = message?;
        let head = message.header();
        let from = head.interface().map(|v| v.to_string()).unwrap_or_default();
        if from.ends_with("ScreenSaver") {
            if let Ok(on) = message.body().deserialize::<bool>() {
                line.say(Word::Locked(on));
            }
        }
    }
    Ok(())
}
/// Smaller lock screens only tell the login service.
fn session(line: &Line) -> zbus::Result<()> {
    let bus = Connection::system()?;
    let service = Proxy::new(
        &bus,
        "org.freedesktop.login1",
        "/org/freedesktop/login1/session/auto",
        "org.freedesktop.login1.Session",
    )?;
    // The signals come from the real path of the session.
    let id: String = service.get_property("Id")?;
    let manager = Proxy::new(
        &bus,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )?;
    let path: zbus::zvariant::OwnedObjectPath = manager.call("GetSession", &(id,))?;
    let service = Proxy::new(
        &bus,
        "org.freedesktop.login1",
        path,
        "org.freedesktop.login1.Session",
    )?;
    let mut last = false;
    for change in service.receive_property_changed::<bool>("LockedHint") {
        let now = change.get()?;
        if now != last {
            last = now;
            line.say(Word::Locked(now));
        }
    }
    Ok(())
}

/// Shows the question of GNOME about logging out.
pub fn log_out() {
    let _ = Command::new("gnome-session-quit")
        .arg("--logout")
        .stdin(Stdio::null())
        .spawn();
}

/// Opens a page in the browser.
pub fn browse(page: &'static str) {
    std::thread::spawn(move || {
        for (tool, first) in [("xdg-open", None), ("gio", Some("open"))] {
            let done = Command::new(tool)
                .args(first)
                .arg(page)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            if done.is_ok_and(|s| s.success()) {
                return;
            }
        }
        let ask = || -> zbus::Result<()> {
            let bus = Connection::session()?;
            let portal = Proxy::new(
                &bus,
                "org.freedesktop.portal.Desktop",
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.OpenURI",
            )?;
            let options = std::collections::HashMap::<&str, Value>::new();
            portal.call_method("OpenURI", &("", page, options))?;
            Ok(())
        };
        let _ = ask();
    });
}
