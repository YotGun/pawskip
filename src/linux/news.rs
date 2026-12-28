//! Asks GitHub for the latest version. It only runs when someone presses the
//! button, and sends nothing but the request itself.
use super::{Line, Word};
use std::{sync::Arc, time::Duration};

pub fn check(line: Line) {
    std::thread::spawn(move || {
        let answer = fetch("https://api.github.com/repos/YotGun/pawskip/releases/latest");
        line.say(Word::News(answer.unwrap_or_default()));
    });
}
fn fetch(url: &str) -> Option<Vec<u8>> {
    // The other choice is a large library that needs a C compiler and CMake.
    #[allow(deprecated)]
    let crypto = Arc::new(rustls::crypto::ring::default_provider());
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(crypto)
        .build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent("Pawskip")
        .build()
        .into();
    let mut answer = agent.get(url).call().ok()?;
    let body = answer.body_mut().with_config().limit(1 << 20);
    body.read_to_vec().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "needs the internet"]
    fn github_answers() {
        let url = "https://api.github.com/repos/microsoft/terminal/releases/latest";
        let answer = fetch(url).unwrap();
        assert!(String::from_utf8_lossy(&answer).contains("tag_name"));
    }
}
