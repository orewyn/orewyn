//! `mode` and the `[cluster]` table: what this instance is in a cluster
//! ([ADR i0264](../../docs/adr/i0264-instance-modes.md)).

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::Key;
use crate::config::file::ConfigFile;
use crate::config::forwarding::ForwardingMode;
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
    let forwards = |e: &ExternalFile| e.forwarding == ForwardingMode::Velocity;
    if secret_file.is_empty() && table.external.values().any(forwards) {
        return Err(bad("forwarding.secret-file", "must name a file"));
    }
    Ok(Cluster::Proxy {
        member,
        games: table.games.clone(),
        external: table.external.clone(),
        secret_file: PathBuf::from(secret_file),
    })
}

/// The keys of the table, a group of [`crate::config::KEYS`].
pub(crate) const KEYS: &[Key] = &[
    Key {
        name: "cluster.name",
        doc: "Name of this instance, as given to `orewyn certs`; plugins read it through `host:instance/read`. Needed by every mode but `standalone`.",
    },
    Key {
        name: "cluster.certificates",
        doc: "Folder with `ca.pem`, `<name>.pem` and `<name>.key`.",
    },
    Key {
        name: "cluster.listen",
        doc: "IP address and port where a game instance accepts links from proxies, and a service instance from game instances. Open it to a private network only.",
    },
    Key {
        name: "cluster.games",
        doc: "The game instances of a proxy, each as `name = \"host:port\"`.",
    },
    Key {
        name: "cluster.external",
        doc: "The external instances of a proxy, Paper or vanilla servers, each as a table `[cluster.external.<name>]` with `address = \"host:port\"` and `forwarding`. `forwarding = \"velocity\"` sends the instance the player's address, UUID, name and skin with Velocity's modern forwarding, signed with the secret of `forwarding.secret-file` or `OREWYN_FORWARDING_SECRET`, and refuses a player whom the instance does not ask it for. `\"none\"`, the default, sends nothing: use it for vanilla. A proxy plugin sends a player to one by its name. A name must not be in `cluster.games` too. The instance must run with `online-mode=false` and must be reachable by the proxy only.",
    },
    Key {
        name: "cluster.service",
        doc: "The service instance that a game instance links to, as one `name = \"host:port\"`. Empty for none.",
    },
    Key {
        name: "cluster.outbox",
        doc: "The file where a game instance with a `cluster.service` keeps the writes that wait for the service instance. It is created when missing. Each instance needs its own, on a local disk.",
    },
];

#[cfg(test)]
mod tests;
