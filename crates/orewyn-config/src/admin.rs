//! The `[metrics]` and `[rcon]` tables: the tools an operator reaches over the
//! network. Both are off by default and bind to localhost
//! ([ADR-0179](../../../docs/adr/ADR-0179-rcon-runs-the-command-registry.md)).

use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::Key;
use crate::config::plugins::bad;
use crate::config::settings::ConfigError;

/// The `[metrics]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct MetricsFile {
    /// Serve the metrics over HTTP.
    pub enabled: bool,
    /// IP address to listen on.
    pub bind: String,
    /// TCP port.
    pub port: u16,
}

impl Default for MetricsFile {
    fn default() -> Self {
        Self {
            enabled: false,
            bind: "127.0.0.1".to_owned(),
            port: 9225,
        }
    }
}

/// Below this, an ordinary slow tick would end the process.
const MIN_TICK_TIME_MS: u64 = 1000;

/// `max-tick-time-ms`: `None` for 0.
pub(crate) fn max_tick_time(ms: u64) -> Result<Option<Duration>, ConfigError> {
    if ms > 0 && ms < MIN_TICK_TIME_MS {
        return Err(bad(
            "max-tick-time-ms",
            &format!("must be at least {MIN_TICK_TIME_MS}, or 0 for no limit"),
        ));
    }
    Ok((ms > 0).then(|| Duration::from_millis(ms)))
}

/// The `[rcon]` table as written.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct RconFile {
    /// Accept RCON clients.
    pub enabled: bool,
    /// IP address to listen on.
    pub bind: String,
    /// TCP port.
    pub port: u16,
    /// The password; RCON does not start without one of 8 characters or more.
    pub password: String,
}

impl Default for RconFile {
    fn default() -> Self {
        Self {
            enabled: false,
            bind: "127.0.0.1".to_owned(),
            port: 25575,
            password: String::new(),
        }
    }
}

impl fmt::Debug for RconFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RconFile")
            .field("enabled", &self.enabled)
            .field("bind", &self.bind)
            .field("port", &self.port)
            .field("password", &"<redacted>")
            .finish()
    }
}

/// The fewest characters of an RCON password.
const MIN_PASSWORD: usize = 8;

/// Where RCON listens and what it asks for.
#[derive(Clone, PartialEq, Eq)]
pub struct RconSettings {
    /// Listen address.
    pub bind: SocketAddr,
    /// The password; at least 8 characters.
    pub password: String,
}

impl fmt::Debug for RconSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RconSettings")
            .field("bind", &self.bind)
            .field("password", &"<redacted>")
            .finish()
    }
}

pub(crate) fn address(key: &'static str, ip: &str, port: u16) -> Result<SocketAddr, ConfigError> {
    let ip: IpAddr = ip
        .parse()
        .map_err(|_| bad(key, &format!("{ip:?} is not an IP address")))?;
    Ok(SocketAddr::new(ip, port))
}

pub(crate) fn metrics(f: &MetricsFile) -> Result<Option<SocketAddr>, ConfigError> {
    let addr = address("metrics.bind", &f.bind, f.port)?;
    Ok(f.enabled.then_some(addr))
}

pub(crate) fn rcon(f: RconFile) -> Result<Option<RconSettings>, ConfigError> {
    let bind = address("rcon.bind", &f.bind, f.port)?;
    if !f.enabled {
        return Ok(None);
    }
    if f.password.chars().count() < MIN_PASSWORD {
        let why = format!("RCON needs a password of at least {MIN_PASSWORD} characters");
        return Err(bad("rcon.password", &why));
    }
    Ok(Some(RconSettings {
        bind,
        password: f.password,
    }))
}

/// The keys of both tables, the last group of [`crate::config::KEYS`].
pub(crate) const KEYS: &[Key] = &[
    Key {
        name: "metrics.enabled",
        doc: "Serve the metrics in the Prometheus text format at `http://<bind>:<port>/metrics`. There is no password: keep it on localhost or behind a firewall. See `docs/reference/metrics.md`.",
    },
    Key {
        name: "metrics.bind",
        doc: "IP address of the metrics endpoint.",
    },
    Key {
        name: "metrics.port",
        doc: "TCP port of the metrics endpoint.",
    },
    Key {
        name: "rcon.enabled",
        doc: "Accept RCON clients (the vanilla protocol). RCON is not encrypted: keep it on localhost or use a tunnel.",
    },
    Key {
        name: "rcon.bind",
        doc: "IP address of RCON.",
    },
    Key {
        name: "rcon.port",
        doc: "TCP port of RCON (vanilla: 25575).",
    },
    Key {
        name: "rcon.password",
        doc: "The RCON password. It is required when RCON is enabled, has at least 8 characters, and is redacted from logs and crash reports.",
    },
];
