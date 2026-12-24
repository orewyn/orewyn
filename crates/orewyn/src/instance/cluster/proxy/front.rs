//! The players of a proxy: its game port and the edge behind it, which holds what
//! each client has seen
//! ([ADR i0267](../../../../../docs/adr/i0267-the-client-view-in-the-proxy.md)).

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context as _;
use orewyn_shared::world::BlockRegistry;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::config::Config;
use crate::edge::EdgeContext;
use crate::instance::cluster::protocol::GameView;
use crate::instance::java::{self, Java};
use crate::instance::running::Parts;
use crate::model::access::Access;
use crate::model::{EdgeLink, RegistrySync, Spawns, WorldInfo, WorldSet};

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
    /// The edge that new connections get.
    serving: watch::Sender<Option<Arc<EdgeContext>>>,
}

impl Front {
    pub(super) fn prepare(config: &Config) -> anyhow::Result<Self> {
        let registries = crate::instance::vanilla::load(&config.data_dir)?;
        let (blocks, _) = crate::instance::vanilla::registries(&config.data_dir, &registries)?;
        Ok(Self {
            config: config.clone(),
            java: Java::prepare(config)?,
            registries,
            blocks,
            access: Arc::new(crate::instance::commands::access(config)?),
            players: CancellationToken::new(),
            connections: TaskTracker::new(),
            serving: watch::Sender::new(None),
        })
    }

    /// Opens the game port.
    pub(super) async fn listen(&self) -> anyhow::Result<(SocketAddr, JoinHandle<()>)> {
        let serving = self.serving.subscribe();
        let edge = move || serving.borrow().clone();
        java::listen(&self.config, edge, &self.players, &self.connections).await
    }

    /// The edge of one link: `true` in `serving` sends new players to it.
    pub(super) fn game(self: &Arc<Self>, link: EdgeLink, serving: bool) -> GameEdge {
        GameEdge {
            front: Arc::clone(self),
            link,
            serving,
            spawns: None,
        }
    }
}

/// The edge of one link, made when the game instance has said what it is.
pub(super) struct GameEdge {
    front: Arc<Front>,
    link: EdgeLink,
    serving: bool,
    spawns: Option<Spawns>,
}

impl GameEdge {
    /// Takes the game instance's view: the first one makes the edge, a later
    /// one moves the spawn points.
    pub(super) fn view(&mut self, view: GameView) -> anyhow::Result<()> {
        anyhow::ensure!(
            view.minecraft == crate::version::PROTOCOL_VERSION,
            "the game instance serves protocol {}, this proxy {}",
            view.minecraft,
            crate::version::PROTOCOL_VERSION
        );
        if let Some(spawns) = &self.spawns {
            for world in view.worlds {
                spawns.set(&world.id, world.spawn);
            }
            return Ok(());
        }
        let spawns = Spawns::default();
        self.spawns = Some(spawns.clone());
        if !self.serving {
            return Ok(());
        }
        let worlds = WorldSet {
            default: view.default_world.clone(),
            max: view.worlds.len(),
            worlds: view
                .worlds
                .iter()
                .map(|w| WorldInfo {
                    id: w.id.clone(),
                    spawn: w.spawn,
                })
                .collect(),
        };
        let parts = Parts {
            link: self.link.clone(),
            worlds,
            blocks: Arc::clone(&self.front.blocks),
            access: Arc::clone(&self.front.access),
            spawns,
            registries: &self.front.registries,
        };
        let front = &self.front;
        let edge = front
            .java
            .context(&front.config, parts, &front.players, |settings| {
                settings.view_distance = Some(view.view_distance);
                settings.simulation_distance = view.simulation_distance;
                settings.dimension_types = view
                    .worlds
                    .iter()
                    .map(|w| (w.id.clone(), w.dimension.clone()))
                    .collect();
            })
            .context("building the edge")?;
        self.front.serving.send_replace(Some(edge));
        Ok(())
    }
}

/// The link is over: no new player gets its edge.
impl Drop for GameEdge {
    fn drop(&mut self) {
        if self.serving && self.spawns.is_some() {
            self.front.serving.send_replace(None);
        }
    }
}
