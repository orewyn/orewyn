//! `mode` and the `[cluster]` table: what this instance is in a cluster
//! ([ADR i0264](../../docs/adr/i0264-instance-modes.md)).

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::Key;
use crate::config::file::ConfigFile;
use crate::config::plugins::bad;
use crate::config::settings::ConfigError;

/// The values of `mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstanceMode {
    /// One instance that players join directly.
    #[default]
    Standalone,
    /// Holds the player connections of a cluster.
    Proxy,
    /// Runs worlds and plugins behind a proxy.
    Game,
}

/// The `[cluster]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct ClusterFile {
    /// The name of this instance, as in its certificate.
    pub name: String,
    /// The folder with `ca.pem` and this instance's certificate and key.
    pub certificates: String,
    /// Where a game instance accepts links from proxies.
    pub listen: String,
    /// The game instances of a proxy: name to `host:port`.
    pub games: BTreeMap<String, String>,
}

impl Default for ClusterFile {
    fn default() -> Self {
        Self {
            name: String::new(),
            certificates: "cluster-certs".to_owned(),
            listen: "127.0.0.1:25566".to_owned(),
            games: BTreeMap::new(),
        }
    }
}

/// Who this instance is in its cluster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// The name in the certificate.
    pub name: String,
    /// The folder of the certificate files.
    pub certificates: PathBuf,
}

/// What this instance is, with what that role needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cluster {
    /// Not part of a cluster.
    Standalone,
    /// Dials its game instances.
    Proxy {
        /// Who it is.
        member: Member,
        /// Name to `host:port`, at least one.
        games: BTreeMap<String, String>,
    },
    /// Accepts links from proxies.
    Game {
        /// Who it is.
        member: Member,
        /// The address of the link listener.
        listen: SocketAddr,
    },
}

pub(crate) fn settings(f: &ConfigFile) -> Result<Cluster, ConfigError> {
    let table = &f.cluster;
    let listen: SocketAddr = table
        .listen
        .parse()
        .map_err(|_| bad("cluster.listen", "must be an IP address and a port"))?;
    let member = || {
        for (key, value) in [
            ("cluster.name", &table.name),
            ("cluster.certificates", &table.certificates),
        ] {
            if value.is_empty() {
                return Err(bad(key, "is needed in this mode"));
            }
        }
        Ok(Member {
            name: table.name.clone(),
            certificates: PathBuf::from(&table.certificates),
        })
    };
    // A listener that the mode would not open is refused, never silently off.
    let refuse = |on: bool, key: &'static str| {
        if on {
            Err(bad(key, "cannot be on in this mode"))
        } else {
            Ok(())
        }
    };
    Ok(match f.mode {
        InstanceMode::Standalone => Cluster::Standalone,
        InstanceMode::Proxy => {
            refuse(f.metrics.enabled, "metrics.enabled")?;
            refuse(f.rcon.enabled, "rcon.enabled")?;
            refuse(f.management.enabled, "management.enabled")?;
            refuse(f.http.enabled, "http.enabled")?;
            refuse(f.query.enabled, "query.enabled")?;
            if table.games.is_empty() {
                return Err(bad("cluster.games", "a proxy needs a game instance"));
            }
            Cluster::Proxy {
                member: member()?,
                games: table.games.clone(),
            }
        }
        InstanceMode::Game => {
            refuse(f.query.enabled, "query.enabled")?;
            Cluster::Game {
                member: member()?,
                listen,
            }
        }
    })
}

/// The keys of the table, a group of [`crate::config::KEYS`].
pub(crate) const KEYS: &[Key] = &[
    Key {
        name: "cluster.name",
        doc: "Name of this instance, as given to `orewyn certs`. Needed by a proxy and a game instance.",
    },
    Key {
        name: "cluster.certificates",
        doc: "Folder with `ca.pem`, `<name>.pem` and `<name>.key`.",
    },
    Key {
        name: "cluster.listen",
        doc: "IP address and port where a game instance accepts links from proxies. Open it to a private network only.",
    },
    Key {
        name: "cluster.games",
        doc: "The game instances of a proxy, each as `name = \"host:port\"`.",
    },
];

#[cfg(test)]
mod tests {
    use crate::config::Config;

    fn refused(toml: &str) -> bool {
        Config::from_toml(toml).is_err()
    }

    #[test]
    fn a_mode_needs_its_keys() {
        const NAME: &str = "[cluster]\nname = \"a\"\n";
        const GAMES: &str = "[cluster.games]\ng = \"127.0.0.1:1\"\n";
        assert!(!refused("mode = \"standalone\""));
        assert!(refused("mode = \"game\""));
        assert!(!refused(&format!("mode = \"game\"\n{NAME}")));
        assert!(refused(&format!("mode = \"proxy\"\n{NAME}")));
        assert!(!refused(&format!("mode = \"proxy\"\n{NAME}{GAMES}")));
        assert!(refused(&format!("mode = \"proxy\"\n{GAMES}")));
        assert!(refused("[cluster]\nlisten = \"localhost\""));
    }

    #[test]
    fn a_listener_that_the_mode_leaves_closed_is_refused() {
        let query = "[query]\nenabled = true\n[cluster]\nname = \"a\"\n";
        assert!(refused(&format!("mode = \"game\"\n{query}")));
        assert!(refused(&format!(
            "mode = \"proxy\"\n{query}[cluster.games]\ng = \"h:1\""
        )));
    }
}
