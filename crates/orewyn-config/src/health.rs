//! The `[health]` table: the liveness and readiness paths that an orchestrator
//! asks. Off by default, on localhost.

use std::net::SocketAddr;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::Key;
use crate::config::admin::address;
use crate::config::settings::{ConfigError, value};

/// Below this, an ordinary slow tick would read as a hung one.
const MIN_HUNG_AFTER_MS: u64 = 1000;

/// The `[health]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct HealthFile {
    /// Answer health checks over HTTP.
    pub enabled: bool,
    /// IP address to listen on.
    pub bind: String,
    /// TCP port.
    pub port: u16,
    /// How long a tick may run before the instance is not alive.
    pub hung_after_ms: u64,
}

impl Default for HealthFile {
    fn default() -> Self {
        Self {
            enabled: false,
            bind: "127.0.0.1".to_owned(),
            port: 9226,
            hung_after_ms: 15_000,
        }
    }
}

/// Where health checks are answered and when a tick counts as hung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HealthSettings {
    /// Listen address, when the listener is on.
    pub listen: Option<SocketAddr>,
    /// How long a tick may run before the instance is not alive, which the
    /// listener and systemd are told.
    pub hung_after: Duration,
}

pub(crate) fn settings(f: &HealthFile) -> Result<HealthSettings, ConfigError> {
    let bind = address("health.bind", &f.bind, f.port)?;
    if f.hung_after_ms < MIN_HUNG_AFTER_MS {
        let why = format!("must be at least {MIN_HUNG_AFTER_MS}");
        return Err(value("health.hung-after-ms", why));
    }
    Ok(HealthSettings {
        listen: f.enabled.then_some(bind),
        hung_after: Duration::from_millis(f.hung_after_ms),
    })
}

/// The keys of the table, a group of [`crate::config::KEYS`].
pub(crate) const KEYS: &[Key] = &[
    Key {
        name: "health.enabled",
        doc: "Answer health checks over HTTP at `http://<bind>:<port>/live` and `/ready`, with 200 or 503 and a short reason. There is no password: keep it on localhost or behind a firewall. See [the operations guide](../guides/operations.md#health-checks).",
    },
    Key {
        name: "health.bind",
        doc: "IP address of the health listener.",
    },
    Key {
        name: "health.port",
        doc: "TCP port of the health listener.",
    },
    Key {
        name: "health.hung-after-ms",
        doc: "Milliseconds that a tick may run before `/live` answers 503 and [systemd](../guides/operations.md#systemd) gets no more watchdog messages, with `health.enabled` off too. At least 1000.",
    },
];
