//! Follows the main volume through PulseAudio, which PipeWire speaks as well.
//! It works wherever the volume is changed: with keys, a headset, the panel of
//! the desktop or another program.
use super::{Line, Word};
use pulseaudio::protocol::{self as pulse, Command};
use std::{ffi::CString, io::BufReader, os::unix::net::UnixStream, time::Duration};

type Heard = (Vec<u8>, bool, u32);
/// Which way it went: 1 louder, 2 quieter, 3 muted, 4 back again.
fn way(last: &Option<Heard>, now: &Heard) -> i32 {
    match last {
        // Another device plays the sound from now on.
        Some(old) if old.0 != now.0 => 0,
        Some(old) if old.1 != now.1 => 3 + old.1 as i32,
        Some(old) if old.2 != now.2 => 1 + (old.2 > now.2) as i32,
        _ => 0,
    }
}

pub fn listen(line: Line) {
    let _ = std::thread::Builder::new()
        .name("volume".into())
        .spawn(move || loop {
            // Without any sound there is simply nothing to hear. The service
            // may start later or start again.
            let _ = follow(&line);
            std::thread::sleep(Duration::from_secs(5));
        });
}
type Sock = BufReader<UnixStream>;
type Failure = Box<dyn std::error::Error>;
fn connect() -> Result<(Sock, u16), Failure> {
    let path = pulseaudio::socket_path_from_env().ok_or("no sound")?;
    let mut sock = BufReader::new(UnixStream::connect(path)?);
    let cookie = pulseaudio::cookie_path_from_env()
        .and_then(|path| std::fs::read(path).ok())
        .unwrap_or_default();
    let mut version = pulse::MAX_VERSION;
    let hello = Command::Auth(pulse::AuthParams {
        version,
        supports_shm: false,
        supports_memfd: false,
        cookie,
    });
    pulse::write_command_message(sock.get_mut(), 0, &hello, version)?;
    let (_, reply) = pulse::read_reply_message::<pulse::AuthReply>(&mut sock, version)?;
    version = version.min(reply.version);
    let mut props = pulse::Props::new();
    props.set(pulse::Prop::ApplicationName, CString::new("Pawskip")?);
    pulse::write_command_message(sock.get_mut(), 1, &Command::SetClientName(props), version)?;
    pulse::read_reply_message::<pulse::SetClientNameReply>(&mut sock, version)?;
    Ok((sock, version))
}
/// How loud the main output is right now. Nothing without one.
fn hear(sock: &mut Sock, version: u16) -> Result<Option<Heard>, Failure> {
    let main = Command::GetSinkInfo(pulse::GetSinkInfo {
        index: None,
        name: Some(CString::new("@DEFAULT_SINK@")?),
    });
    pulse::write_command_message(sock.get_mut(), 3, &main, version)?;
    match pulse::read_reply_message::<pulse::SinkInfo>(sock, version) {
        Ok((_, sink)) => {
            let loud = sink.cvolume.channels().iter().map(|v| v.as_u32()).max();
            let name = sink.name.to_bytes().to_vec();
            Ok(Some((name, sink.muted, loud.unwrap_or(0))))
        }
        Err(pulse::ProtocolError::ServerError(_)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn follow(line: &Line) -> Result<(), Failure> {
    // Events and answers would mix on one line, so the events get their own.
    let (mut events, version) = connect()?;
    let mask = pulse::SubscriptionMask::SINK | pulse::SubscriptionMask::SERVER;
    pulse::write_command_message(events.get_mut(), 2, &Command::Subscribe(mask), version)?;
    pulse::read_ack_message(&mut events)?;
    let (mut sock, version) = connect()?;
    let mut last = hear(&mut sock, version)?;
    loop {
        pulse::read_command_message(&mut events, version)?;
        let now = hear(&mut sock, version)?;
        if let Some(now) = &now {
            let way = way(&last, now);
            if way > 0 {
                line.say(Word::Volume(way));
            }
        }
        last = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ways() {
        let at = |name: &str, muted: bool, loud: u32| (name.as_bytes().to_vec(), muted, loud);
        let last = Some(at("a", false, 50));
        assert_eq!(way(&last, &at("a", false, 60)), 1);
        assert_eq!(way(&last, &at("a", false, 40)), 2);
        assert_eq!(way(&last, &at("a", true, 50)), 3);
        assert_eq!(way(&Some(at("a", true, 50)), &at("a", false, 50)), 4);
        assert_eq!(way(&last, &at("a", false, 50)), 0);
        assert_eq!(way(&last, &at("b", false, 90)), 0);
        assert_eq!(way(&None, &at("a", false, 90)), 0);
    }
}
