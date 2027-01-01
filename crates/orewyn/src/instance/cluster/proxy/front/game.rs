//! The edge of the link to one game instance.

use crate::clock::SystemClock;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, OnceLock};

use anyhow::Context as _;
use tokio::sync::watch;
use uuid::Uuid;

use super::Front;
use super::added::Added;
use crate::edge::Member;
use crate::instance::cluster::protocol::{GameView, PlayerCard};
use crate::instance::running::Parts;
use crate::model::{EdgeLink, ListedPlayer, Spawns, WorldInfo, WorldSet};
use crate::net::auth::session::{Profile, ProfileProperty};

/// The edge of one link, made when the game instance has said what it is.
pub(in crate::instance::cluster::proxy) struct GameEdge {
    pub(super) front: Arc<Front>,
    pub(super) link: EdgeLink,
    /// Told once the game instance can take players.
    pub(super) linked: watch::Sender<BTreeSet<String>>,
    pub(super) name: String,
    pub(super) spawns: OnceLock<Spawns>,
    /// The added entries of the game instance, until the edge is made.
    pub(super) added: Mutex<Added>,
}

impl GameEdge {
    /// Takes the game instance's view: the first one makes the edge, a later
    /// one moves the spawn points.
    pub(in crate::instance::cluster::proxy) fn view(&self, view: GameView) -> anyhow::Result<()> {
        anyhow::ensure!(
            view.minecraft == crate::version::PROTOCOL_VERSION,
            "the game instance serves protocol {}, this proxy {}",
            view.minecraft,
            crate::version::PROTOCOL_VERSION
        );
        if let Some(spawns) = self.spawns.get() {
            for world in view.worlds {
                spawns.set(&world.id, world.spawn, world.rotation);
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
                    rotation: w.rotation,
                })
                .collect(),
            // ponytail: the view does not say which worlds are hardcore, so a proxied
            // client has no hardcore hearts. Upgrade path: add it to the view.
            hardcore: BTreeSet::new(),
        };
        let mut registries = self.front.registries.clone();
        self.lock_added().add_to(&mut registries);
        if !view.tags.is_empty() {
            registries.tags = view.tags;
        }
        let parts = Parts {
            players: None,
            link: self.link.clone(),
            worlds,
            blocks: Arc::clone(&self.front.blocks),
            access: Arc::clone(&self.front.access),
            spawns,
            // Its own: the game instance tells them with the first player it tells.
            tags: crate::model::LiveTags::default(),
            registries: &registries,
            clock: Arc::new(SystemClock),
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
    pub(in crate::instance::cluster::proxy) fn drain(&self) {
        tracing::info!(service.peer.name = %self.name, "game instance drains");
        self.front.shared.set_draining(&self.name, true);
        self.unlink();
    }

    /// Takes the edge away. It comes before the players hear that the link
    /// ended, so that they see the instance as lost.
    pub(in crate::instance::cluster::proxy) fn unlink(&self) {
        self.front.shared.set_game(&self.name, None);
        self.front.shared.directory.forget(&self.name);
    }

    /// The profile properties of one of this proxy's players.
    pub(in crate::instance::cluster::proxy) fn properties(
        &self,
        uuid: Uuid,
    ) -> Vec<ProfileProperty> {
        let edge = self.front.shared.game(&self.name);
        let member = edge.and_then(|edge| edge.roster.get(uuid));
        member.map(|m| m.profile.properties).unwrap_or_default()
    }

    /// Takes in an entry of the game instance's player list.
    pub(in crate::instance::cluster::proxy) fn list(&self, player: ListedPlayer) {
        self.front.shared.directory.list(&self.name, player);
    }

    /// Drops one.
    pub(in crate::instance::cluster::proxy) fn unlist(&self, uuid: Uuid) {
        self.front.shared.directory.unlist(&self.name, uuid);
    }

    /// Takes in a player of another proxy, who gets an entity ID of this one.
    pub(in crate::instance::cluster::proxy) fn introduce(&self, card: PlayerCard) {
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
            nickname: None,
        };
        edge.roster.introduce(card.stay, member);
    }

    /// Forgets a player of another proxy.
    pub(in crate::instance::cluster::proxy) fn forget(&self, uuid: Uuid, stay: u64) {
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
