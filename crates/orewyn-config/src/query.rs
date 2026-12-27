//! The `[query]` table: the vanilla Query protocol over UDP. Off by default and bound to
//! localhost ([ADR-0254](../../../docs/adr/ADR-0254-the-query-listener.md)).

use std::net::SocketAddr;

use serde::{Deserialize, Serialize};

use crate::config::Key;
use crate::config::admin::address;
use crate::config::settings::ConfigError;

/// The `[query]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct QueryFile {
    /// Answer the Query protocol.
    pub enabled: bool,
    /// IP address to listen on.
    pub bind: String,
    /// UDP port; 0 is the game port.
    pub port: u16,
}

impl Default for QueryFile {
    fn default() -> Self {
        Self {
            enabled: false,
            bind: "127.0.0.1".to_owned(),
            port: 0,
        }
    }
}

pub(crate) fn settings(f: &QueryFile, game_port: u16) -> Result<Option<SocketAddr>, ConfigError> {
    let port = if f.port == 0 { game_port } else { f.port };
    let addr = address("query.bind", &f.bind, port)?;
    Ok(f.enabled.then_some(addr))
}

/// The keys of the table, a group of [`crate::config::KEYS`].
pub(crate) const KEYS: &[Key] = &[
    Key {
        name: "query.enabled",
        doc: "Answer the vanilla Query protocol over UDP: the MOTD, the world, and the players online with their names. Anyone who can reach the port can ask.",
    },
    Key {
        name: "query.bind",
        doc: "IP address of the Query listener. `0.0.0.0` opens it to every machine that reaches the host.",
    },
    Key {
        name: "query.port",
        doc: "UDP port of the Query listener; 0 is the port of the game, as in vanilla.",
    },
];
