//! The one place where secrets and player addresses are removed from what an
//! instance writes for people: logs, crash reports and the config and replay
//! in them ([ADR 0251](../../../docs/adr/0251-one-redaction-module.md)).
//!
//! `ponytail:` secrets are found by name (`password`, `token`, ...) and every
//! plugin setting in a report is hidden. A plugin that logs a secret under
//! another name is not caught. Upgrade path: a `secret` setting type in the
//! plugin manifest, registered with [`protect`].

use std::io::Write;
use std::net::Ipv4Addr;
use std::sync::{Mutex, PoisonError};

mod addresses;
mod config;
mod folder;

use crate::config::Config;
use crate::kernel::replay::TickRecord;
use crate::model::{ClientAction, ConnectionInfo, Input, ListCall, ManagementCall};
use addresses::{scrub, v4, v6};
pub use config::config;
pub(crate) use folder::protect_settings;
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

/// An address of a ban that a client sent, in place of which a replay reads
/// the unspecified one.
fn anonymise_bans(call: &mut ListCall<crate::model::IpBanEdit, String>) {
    let unknown = Ipv4Addr::UNSPECIFIED.to_string();
    match call {
        ListCall::Set(bans) | ListCall::Add(bans) => bans
            .iter_mut()
            .filter_map(|b| b.ip.as_mut())
            .for_each(|ip| ip.clone_from(&unknown)),
        ListCall::Remove(ips) => ips.iter_mut().for_each(|ip| ip.clone_from(&unknown)),
        ListCall::Get | ListCall::Clear => {}
    }
}

/// Hides what a recorded tick holds about players' addresses and secrets. The
/// digest stays, so a replay differs only where a plugin used an address.
pub fn replay(tick: &mut TickRecord) {
    for input in &mut tick.inputs {
        let connection = match input {
            Input::Joined { connection, .. } => connection,
            Input::Login(request) => &mut request.connection,
            Input::Status(request) => &mut request.connection,
            // Lines that people typed, such as `ban-ip`.
            Input::Console(line) | Input::Rcon(line) => {
                *line = text(line);
                continue;
            }
            Input::Acted(acted) => {
                if let ClientAction::Chat(line)
                | ClientAction::Command(line)
                | ClientAction::Suggest { line, .. } = &mut acted.action
                {
                    *line = text(line);
                }
                continue;
            }
            // Bans of the management protocol name addresses.
            Input::Management(ManagementCall::IpBans(call)) => {
                anonymise_bans(call);
                continue;
            }
            Input::Folder(change) => {
                folder::hide(change);
                continue;
            }
            // Proxies name the client in headers.
            Input::Http(request) => {
                for (_, value) in &mut request.headers {
                    *value = text(value);
                }
                continue;
            }
            _ => continue,
        };
        anonymise(connection);
    }
    for reload in &mut tick.reload {
        if let Some(c) = &mut reload.config {
            *c = config(c);
        }
    }
    for line in tick.outputs.iter_mut().flatten() {
        *line = text(line);
    }
}

fn anonymise(connection: &mut ConnectionInfo) {
    connection.remote_ip = Ipv4Addr::UNSPECIFIED.into();
    // Proxies that forward addresses put them in the host name.
    connection.host = text(&connection.host);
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
        let clean = if self.addresses {
            secrets(&line)
        } else {
            text(&line)
        };
        self.to.write_all(clean.as_bytes())?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.to.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
