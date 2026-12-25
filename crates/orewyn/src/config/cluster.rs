//! `mode` and the `[cluster]` table: what this instance is in a cluster
//! ([ADR i0264](../../docs/adr/i0264-instance-modes.md)).

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::file::ConfigFile;
use crate::config::forwarding::ForwardingMode;
use crate::config::plugins::bad;
use crate::config::settings::ConfigError;

mod keys;

pub(crate) use keys::KEYS;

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
    /// Keeps the data that the instances of a cluster share.
    Service,
}

/// The `[cluster]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct ClusterFile {
    /// The name of this instance, as in its certificate.
    pub name: String,
    /// The folder with `ca.pem` and this instance's certificate and key.
    pub certificates: String,
    /// Where a game or service instance accepts links.
    pub listen: String,
    /// The game instances of a proxy: name to `host:port`.
    pub games: BTreeMap<String, String>,
    /// The external instances of a proxy, by name.
    pub external: BTreeMap<String, ExternalFile>,
    /// Where the players of a lost game instance go, in order.
    pub fallback: Vec<String>,
    /// The service instance of a game instance: name to `host:port`, at most one.
    pub service: BTreeMap<String, String>,
    /// Where a game instance keeps the writes that wait for the service instance.
    pub outbox: String,
}

impl Default for ClusterFile {
    fn default() -> Self {
        Self {
            name: String::new(),
            certificates: "cluster-certs".to_owned(),
            listen: "127.0.0.1:25566".to_owned(),
            games: BTreeMap::new(),
            external: BTreeMap::new(),
            fallback: Vec::new(),
            service: BTreeMap::new(),
            outbox: "outbox.db".to_owned(),
        }
    }
}

/// One entry of `[cluster.external]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalFile {
    /// Its `host:port`.
    pub address: String,
    /// Whether the proxy forwards who a player is to it.
    #[serde(default)]
    pub forwarding: ForwardingMode,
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
        /// External instances, by name.
        external: BTreeMap<String, ExternalFile>,
        /// The file with the secret for those that take forwarding, read when
        /// the environment has none.
        secret_file: PathBuf,
        /// Where the players of a lost game instance go; empty for every game instance.
        fallback: Vec<String>,
    },
    /// Accepts links from proxies.
    Game {
        /// Who it is.
        member: Member,
        /// The address of the link listener.
        listen: SocketAddr,
        /// The name and `host:port` of the service instance, if the cluster has one.
        service: Option<(String, String)>,
        /// The file of the writes that wait for it.
        outbox: PathBuf,
    },
    /// Accepts links from game instances.
    Service {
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
    // Services that the mode would not dial are refused, like listeners.
    refuse(
        f.mode != InstanceMode::Game && !table.service.is_empty(),
        "cluster.service",
    )?;
    refuse(
        f.mode != InstanceMode::Proxy && !table.external.is_empty(),
        "cluster.external",
    )?;
    // An instance with no worlds has none of these listeners.
    let refuse_admin = || {
        refuse(f.metrics.enabled, "metrics.enabled")?;
        refuse(f.rcon.enabled, "rcon.enabled")?;
        refuse(f.management.enabled, "management.enabled")?;
        refuse(f.http.enabled, "http.enabled")?;
        refuse(f.query.enabled, "query.enabled")
    };
    refuse(
        f.mode != InstanceMode::Proxy && !table.fallback.is_empty(),
        "cluster.fallback",
    )?;
    Ok(match f.mode {
        InstanceMode::Standalone => Cluster::Standalone,
        InstanceMode::Proxy => {
            refuse_admin()?;
            proxy(table, member()?, &f.forwarding.secret_file)?
        }
        InstanceMode::Game => {
            refuse(f.query.enabled, "query.enabled")?;
            if table.service.len() > 1 {
                return Err(bad("cluster.service", "names one service instance at most"));
            }
            if table.outbox.is_empty() {
                return Err(bad("cluster.outbox", "names a file"));
            }
            Cluster::Game {
                member: member()?,
                listen,
                service: table.service.clone().pop_first(),
                outbox: PathBuf::from(&table.outbox),
            }
        }
        InstanceMode::Service => {
            refuse_admin()?;
            Cluster::Service {
                member: member()?,
                listen,
            }
        }
    })
}

fn proxy(table: &ClusterFile, member: Member, secret_file: &str) -> Result<Cluster, ConfigError> {
    if table.games.is_empty() {
        return Err(bad("cluster.games", "a proxy needs a game instance"));
    }
    if table.external.keys().any(|n| table.games.contains_key(n)) {
        return Err(bad("cluster.external", "a name is in `cluster.games` too"));
    }
    let known = |n: &String| table.games.contains_key(n) || table.external.contains_key(n);
    if !table.fallback.iter().all(known) {
        return Err(bad("cluster.fallback", "names no instance of the cluster"));
    }
    let forwards = |e: &ExternalFile| e.forwarding == ForwardingMode::Velocity;
    if secret_file.is_empty() && table.external.values().any(forwards) {
        return Err(bad("forwarding.secret-file", "must name a file"));
    }
    Ok(Cluster::Proxy {
        member,
        games: table.games.clone(),
        external: table.external.clone(),
        secret_file: PathBuf::from(secret_file),
        fallback: table.fallback.clone(),
    })
}

#[cfg(test)]
mod tests;
