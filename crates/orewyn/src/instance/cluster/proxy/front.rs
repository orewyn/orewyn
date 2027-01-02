//! The players of a proxy: its game port and the edges behind it, one for each
//! game instance, which hold what each client has seen
//! ([ADR-0293](../../../../../docs/adr/ADR-0293-the-client-view-in-the-proxy.md)).

use crate::clock::Clock;
use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use orewyn_shared::world::BlockRegistry;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::config::{Config, ExternalFile};
use crate::edge::Shared;
use crate::instance::java::{self, Java};
use crate::instance::metrics::Metrics;
use crate::model::access::Access;
use crate::model::command::PROXY_COMMANDS;
use crate::model::{EdgeLink, RegistrySync};

mod added;
mod game;

pub(super) use game::GameEdge;

/// What every edge of a proxy is made of, read once at the start.
pub(super) struct Front {
    config: Config,
    java: Java,
    registries: RegistrySync,
    blocks: Arc<BlockRegistry>,
    access: Arc<Access>,
    /// Cancelled when the players must go.
    pub(super) players: CancellationToken,
    /// The connections of the players.
    pub(super) connections: TaskTracker,
    /// The players, and the edge of each linked game instance.
    shared: Arc<Shared>,
}

/// Turns off the proxy's commands that the config names, and takes the levels that it
/// gives them. The proxy has [`PROXY_COMMANDS`] alone, so another name is a mistake.
fn set_commands(shared: &Shared, disabled: &[String], permissions: &BTreeMap<String, u8>) {
    shared.set_commands_off(disabled);
    for name in disabled {
        if !PROXY_COMMANDS.contains(&name.as_str()) {
            tracing::warn!(
                minecraft.command.name = name.as_str(),
                "commands.disabled names no command"
            );
        }
    }
    let mut levels = BTreeMap::new();
    for (permission, level) in permissions {
        match permission.strip_prefix("orewyn:command.") {
            Some(name) if PROXY_COMMANDS.contains(&name) => {
                levels.insert(name.to_owned(), *level);
            }
            _ => tracing::warn!(
                minecraft.command.permission = permission.as_str(),
                "commands.permissions names no permission"
            ),
        }
    }
    shared.set_command_levels(levels);
}

impl Front {
    pub(super) fn prepare(
        config: &Config,
        metrics: &Metrics,
        clock: &Arc<dyn Clock>,
    ) -> anyhow::Result<Self> {
        let data = &config.data_dir;
        let report = crate::instance::vanilla::read_blocks(data)?;
        let registries = crate::instance::vanilla::load(data, &report)?;
        let (blocks, _) = crate::instance::vanilla::registries(data, &report, &registries)?;
        let shared = Arc::new(Shared::new(config.max_logins_per_address_per_minute));
        let commands = &config.commands;
        set_commands(&shared, &commands.disabled, &commands.levels());
        shared.set_commit(env!("OREWYN_COMMIT"));
        Ok(Self {
            config: config.clone(),
            java: Java::prepare(config, metrics, clock)?,
            registries,
            blocks,
            access: Arc::new(crate::instance::commands::access(config)?),
            players: CancellationToken::new(),
            connections: TaskTracker::new(),
            shared,
        })
    }

    /// Lets plugins send players to these external instances.
    pub(super) fn external(
        &self,
        external: &BTreeMap<String, ExternalFile>,
        secret_file: &Path,
    ) -> anyhow::Result<()> {
        self.shared
            .set_external(java::external(external, secret_file)?);
        Ok(())
    }

    /// Sets where the players of a lost game instance go.
    pub(super) fn fallback(&self, order: &[String]) {
        self.shared.set_fallback(order.to_vec());
    }

    /// Sets where the players go when this proxy stops.
    pub(super) fn successor(&self, address: Option<&(String, u16)>) {
        if let Some(address) = address {
            self.shared.set_successor(address.clone());
        }
    }

    /// Sends each login to the kernel of the proxy's own plugins first.
    pub(super) fn plugins(&self, link: EdgeLink) {
        self.shared.set_proxy(link);
    }

    /// The players in play, on every game instance.
    pub(super) fn online(&self) -> usize {
        usize::try_from(self.shared.online()).unwrap_or(usize::MAX)
    }

    /// Whether the linked game instance `name` takes new players.
    pub(super) fn takes_players(&self, name: &str) -> bool {
        !self.shared.draining(name)
    }

    /// Opens the game port.
    pub(super) async fn listen(&self) -> anyhow::Result<(SocketAddr, JoinHandle<()>)> {
        let shared = Arc::clone(&self.shared);
        let edge = move || shared.first_game();
        java::listen(&self.config, edge, &self.players, &self.connections).await
    }

    /// The edge of the link to the game instance `name`.
    pub(super) fn game(
        self: &Arc<Self>,
        name: &str,
        link: EdgeLink,
        linked: watch::Sender<BTreeSet<String>>,
    ) -> GameEdge {
        // A new link is of an instance that has started again.
        self.shared.set_draining(name, false);
        GameEdge {
            front: Arc::clone(self),
            link,
            linked,
            name: name.to_owned(),
            spawns: OnceLock::new(),
            added: Mutex::default(),
        }
    }
}
