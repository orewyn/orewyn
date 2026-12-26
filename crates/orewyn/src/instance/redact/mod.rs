//! The one place where secrets and player addresses are removed from what an
//! instance writes for people: logs, crash reports and the config and replay
//! in them ([ADR-0178](../../../docs/adr/ADR-0178-one-redaction-module.md)).
//!
//! `ponytail:` secrets are found by name (`password`, `token`, ...) and every
//! plugin setting in a report is hidden. A plugin that logs a secret under
//! another name is not caught. Upgrade path: a `secret` setting type in the
//! plugin manifest, registered with [`protect`].

use std::io::Write;
use std::sync::{Mutex, PoisonError};

mod addresses;
mod cluster;
mod config;
mod folder;
mod recorded;

use crate::config::Config;
use crate::instance::logging::logfmt;
use addresses::{scrub, v4, v6};
pub use config::config;
pub(crate) use folder::protect_settings;
pub use recorded::replay;
use tracing_subscriber::fmt::MakeWriter;

/// What a secret is replaced with.
const SECRET: &str = "<redacted>";
/// What an address is replaced with.
const ADDRESS: &str = "<ip>";
/// A shorter secret is not searched for in free text: it would match words.
const MIN_PROTECTED: usize = 3;

static SECRETS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Remembers a secret, so that [`text`] removes it wherever it appears.
pub fn protect(secret: &str) {
    if secret.len() < MIN_PROTECTED {
        return;
    }
    let mut all = SECRETS.lock().unwrap_or_else(PoisonError::into_inner);
    if !all.iter().any(|s| s == secret) {
        all.push(secret.to_owned());
        // A line holds it as logfmt writes it.
        let mut escaped = String::new();
        logfmt::escape(&mut escaped, secret);
        all.extend((escaped != secret).then_some(escaped));
        // Longest first, so a secret that holds another one goes as a whole.
        all.sort_by_key(|s| std::cmp::Reverse(s.len()));
    }
}

/// Protects the value of a plugin setting whose name says that it is a secret.
pub fn protect_setting(key: &str, value: &str) {
    if secret_name(key) {
        protect(value);
    }
}

/// Protects every secret that the config holds.
pub fn protect_config(config: &Config) {
    if let Some(rcon) = &config.rcon {
        protect(&rcon.password);
    }
    if let Some(secret) = config.management.as_ref().and_then(|m| m.secret.as_deref()) {
        protect(secret);
    }
    // A SQLite URL is a path with no password, and logs name it.
    if !config.database.url.starts_with("sqlite:") {
        protect(&config.database.url);
    }
}

fn secret_name(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    ["password", "passwd", "secret", "token", "credential", "key"]
        .iter()
        .any(|w| {
            // `key` alone or as a suffix, not `keep-alive` or `keys`.
            if *w == "key" {
                key == "key" || key.ends_with("-key") || key.ends_with("_key")
            } else {
                key.contains(w)
            }
        })
}

/// `input` without protected secrets and without IP addresses. Loopback and
/// unspecified addresses stay: they name this machine, not a player.
#[must_use]
pub fn text(input: &str) -> String {
    let out = secrets(input);
    let out = scrub(&out, |c| c.is_ascii_digit() || c == '.', v4);
    scrub(&out, |c| c.is_ascii_hexdigit() || c == ':' || c == '.', v6)
}

/// What may leave the instance of `input`: [`text`], or only without the
/// secrets when player addresses are shown (`log.player-addresses`).
pub(crate) fn line(input: &str, addresses: bool) -> String {
    if addresses {
        secrets(input)
    } else {
        text(input)
    }
}

/// `input` without protected secrets.
fn secrets(input: &str) -> String {
    let mut out = input.to_owned();
    {
        let all = SECRETS.lock().unwrap_or_else(PoisonError::into_inner);
        for secret in all.iter() {
            out = out.replace(secret.as_str(), SECRET);
        }
    }
    out
}

/// A log output that passes everything through [`text`], or, when player
/// addresses are shown, only removes the secrets.
#[derive(Debug, Clone)]
pub struct Redacted<M> {
    /// Where the clean lines go.
    pub to: M,
    /// Whether player addresses stay (`log.player-addresses`).
    pub addresses: bool,
}

/// The writer of one log line.
#[derive(Debug)]
pub struct RedactedWriter<W> {
    to: W,
    addresses: bool,
}

impl<'a, M: MakeWriter<'a>> MakeWriter<'a> for Redacted<M> {
    type Writer = RedactedWriter<M::Writer>;

    fn make_writer(&'a self) -> Self::Writer {
        RedactedWriter {
            to: self.to.make_writer(),
            addresses: self.addresses,
        }
    }
}

impl<W: Write> Write for RedactedWriter<W> {
    /// The subscriber writes one whole event at a time, so a secret is never
    /// split over two calls.
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let line = String::from_utf8_lossy(buf);
        let clean = self::line(&line, self.addresses);
        self.to.write_all(clean.as_bytes())?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.to.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::addresses::anonymise_bans;
    use super::*;
    use crate::model::ListCall;

    #[test]
    fn addresses_go_and_other_text_stays() {
        let input = "peer=203.0.113.7:5555 [2001:db8::1]:80 \u{1b}[0m2001:db8::2 \
                     at crate::net::add 12:34:56 26.4.1 local 127.0.0.1:25565 ::1";
        assert_eq!(
            text(input),
            "peer=<ip>:5555 [<ip>]:80 \u{1b}[0m<ip> \
             at crate::net::add 12:34:56 26.4.1 local 127.0.0.1:25565 ::1"
        );
    }

    #[test]
    fn a_recorded_ban_loses_its_address() {
        let ips = vec!["203.0.113.7".to_owned()];
        let mut call = ListCall::Remove(ips);
        anonymise_bans(&mut call);
        assert_eq!(call, ListCall::Remove(vec!["0.0.0.0".to_owned()]));
    }

    #[test]
    fn a_config_loses_secrets_settings_and_url_credentials() {
        let out = config(
            "motd = \"hi\"\nservices-discovery-url = \"https://a:b@x.test/p?k=v\"\n\
             [rcon]\npassword = \"planted\"\n\
             [plugins.\"a:b\"]\nsettings = { webhook = \"planted2\" }\n",
        );
        assert!(!out.contains("planted") && !out.contains("a:b@") && !out.contains("k=v"));
        assert!(out.contains("motd = \"hi\"") && out.contains("x.test/p"));
    }
}
