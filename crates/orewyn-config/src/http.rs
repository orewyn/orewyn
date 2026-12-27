//! The `[http]` table: the listener that hands requests to plugins. Off by
//! default and bound to localhost
//! ([ADR-0232](../../../docs/adr/ADR-0232-plugins-serve-http-through-the-instance.md)).

use std::net::{IpAddr, SocketAddr};

use serde::{Deserialize, Serialize};

use crate::config::Key;
use crate::config::network::positive;
use crate::config::plugins::bad;
use crate::config::settings::ConfigError;

/// The `[http]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct HttpFile {
    /// Listen for HTTP and hand the requests to plugins.
    pub enabled: bool,
    /// IP address to listen on.
    pub bind: String,
    /// TCP port.
    pub port: u16,
    /// Most connections at once from one address.
    pub max_connections_per_address: u32,
}

/// The listener, when it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HttpSettings {
    /// Where it listens.
    pub bind: SocketAddr,
    /// Most connections at once from one address.
    pub max_connections_per_address: usize,
}

impl Default for HttpFile {
    fn default() -> Self {
        Self {
            enabled: false,
            bind: "127.0.0.1".to_owned(),
            port: 8765,
            max_connections_per_address: 16,
        }
    }
}

pub(crate) fn settings(f: &HttpFile) -> Result<Option<HttpSettings>, ConfigError> {
    let ip: IpAddr = f
        .bind
        .parse()
        .map_err(|_| bad("http.bind", &format!("{:?} is not an IP address", f.bind)))?;
    let max_connections_per_address = positive(
        "http.max-connections-per-address",
        f.max_connections_per_address,
    )?;
    Ok(f.enabled.then_some(HttpSettings {
        bind: SocketAddr::new(ip, f.port),
        max_connections_per_address,
    }))
}

/// The keys of the table.
pub(crate) const KEYS: &[Key] = &[
    Key {
        name: "http.enabled",
        doc: "Serve HTTP for the plugins that have the permission `host:http/serve`, at `http://<bind>:<port>/<namespace>/<name>/`. The instance checks no password: each plugin checks its own callers.",
    },
    Key {
        name: "http.bind",
        doc: "IP address of the HTTP listener. On localhost, only requests whose `Host` is localhost are taken. It has no TLS: put a reverse proxy in front to reach it from other machines.",
    },
    Key {
        name: "http.port",
        doc: "TCP port of the HTTP listener.",
    },
    Key {
        name: "http.max-connections-per-address",
        doc: "Most connections at once from one address (an IPv6 `/64` is one address), of the listener's 64. A connection over it is closed. A reverse proxy has one address for all its clients, so raise it to 64 behind one.",
    },
];
