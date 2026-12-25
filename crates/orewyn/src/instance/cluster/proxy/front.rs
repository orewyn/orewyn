//! The players of a proxy: its game port and the edges behind it, one for each
//! game instance, which hold what each client has seen
//! ([ADR i0267](../../../../../docs/adr/i0267-the-client-view-in-the-proxy.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use anyhow::Context as _;
use orewyn_shared::world::BlockRegistry;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use uuid::Uuid;

use crate::config::{Config, ExternalFile};
use crate::edge::{Member, Shared};
use crate::instance::cluster::protocol::{GameView, PlayerCard};
use crate::instance::java::{self, Java};
use crate::instance::running::Parts;
use crate::model::access::Access;
use crate::model::{EdgeLink, ListedPlayer, RegistrySync, Spawns, WorldInfo, WorldSet};
use crate::net::auth::session::{Profile, ProfileProperty};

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
            shared: Arc::new(Shared::new(config.max_logins_per_address_per_minute)),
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
        }
    }
}

/// The edge of one link, made when the game instance has said what it is.
pub(super) struct GameEdge {
    front: Arc<Front>,
    link: EdgeLink,
    /// Told once the game instance can take players.
    linked: watch::Sender<BTreeSet<String>>,
    name: String,
    spawns: OnceLock<Spawns>,
}

impl GameEdge {
    /// Takes the game instance's view: the first one makes the edge, a later
    /// one moves the spawn points.
    pub(super) fn view(&self, view: GameView) -> anyhow::Result<()> {
        anyhow::ensure!(
            view.minecraft == crate::version::PROTOCOL_VERSION,
            "the game instance serves protocol {}, this proxy {}",
            view.minecraft,
            crate::version::PROTOCOL_VERSION
        );
        if let Some(spawns) = self.spawns.get() {
            for world in view.worlds {
                spawns.set(&world.id, world.spawn);
            }
            return Ok(());
        }
        // Asked to drain before it said what it is: it gets no edge.
        if self.front.shared.draining(&self.name) {
            return Ok(());
        }
        let spawns = Spawns::default();
        let _ = self.spawns.set(spawns.clone());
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
            // ponytail: the view does not say which worlds are hardcore, so a proxied
            // client has no hardcore hearts. Upgrade path: add it to the view.
            hardcore: BTreeSet::new(),
        };
        let parts = Parts {
            players: None,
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
                settings.simulation_distance = Some(view.simulation_distance);
                settings.dimension_types = view
                    .worlds
                    .iter()
                    .map(|w| (w.id.clone(), w.dimension.clone()))
                    .collect();
            })
            .context("building the edge")?;
        let shared = Arc::clone(&self.front.shared);
        let edge = Arc::into_inner(edge)
            .context("the edge is in use before it is shared")?
            .sharing(shared, self.name.clone());
        self.front.shared.set_game(&self.name, Some(Arc::new(edge)));
        self.linked.send_modify(|linked| {
            linked.insert(self.name.clone());
        });
        Ok(())
    }

    /// Gives the game instance no more players: it stops.
    pub(super) fn drain(&self) {
        tracing::info!(game = %self.name, "game instance drains");
        self.front.shared.set_draining(&self.name, true);
        self.unlink();
    }

    /// Takes the edge away. It comes before the players hear that the link
    /// ended, so that they see the instance as lost.
    pub(super) fn unlink(&self) {
        self.front.shared.set_game(&self.name, None);
        self.front.shared.directory.forget(&self.name);
    }

    /// The profile properties of one of this proxy's players.
    pub(super) fn properties(&self, uuid: Uuid) -> Vec<ProfileProperty> {
        let edge = self.front.shared.game(&self.name);
        let member = edge.and_then(|edge| edge.roster.get(uuid));
        member.map(|m| m.profile.properties).unwrap_or_default()
    }

    /// Takes in an entry of the game instance's player list.
    pub(super) fn list(&self, player: ListedPlayer) {
        self.front.shared.directory.list(&self.name, player);
    }

    /// Drops one.
    pub(super) fn unlist(&self, uuid: Uuid) {
        self.front.shared.directory.unlist(&self.name, uuid);
    }

    /// Takes in a player of another proxy, who gets an entity ID of this one.
    pub(super) fn introduce(&self, card: PlayerCard) {
        let Some(edge) = self.front.shared.game(&self.name) else {
            return;
        };
        let member = Member {
            entity_id: self.front.shared.entity_id(),
            profile: Profile {
                id: card.uuid,
                name: card.name,
                properties: card.properties,
            },
            skin_parts: card.skin_parts,
            allows_listing: false,
            vanished: false,
        };
        edge.roster.introduce(card.stay, member);
    }

    /// Forgets a player of another proxy.
    pub(super) fn forget(&self, uuid: Uuid, stay: u64) {
        if let Some(edge) = self.front.shared.game(&self.name) {
            edge.roster.forget(uuid, stay);
        }
    }
}

/// The link is over: no player gets its edge any more.
impl Drop for GameEdge {
    fn drop(&mut self) {
        self.unlink();
    }
}
