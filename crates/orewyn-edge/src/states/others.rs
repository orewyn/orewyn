//! Showing others: the tab list and the entities in view
//! ([ADR-0239](../../../../docs/adr/ADR-0239-tracking-in-the-tick.md)).

use crate::edge::registries::list;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::{Disguise, EntityUpdate, GameMode, SignedSkin, TabListing, Tracked};
use crate::protocol::generated::play::clientbound::{PlayerInfoRemove, RemoveEntities};
use crate::protocol::generated::types::GameType;
use crate::protocol::{PrefixedVec, Uuid, VarInt, marker};

use super::board::Board;
use super::entity::{data, update_frames};
use super::{gestures, waypoint};
use crate::edge::{context::EdgeContext, error::EdgeError, io::Io};

mod disguise;
mod gesture;
mod list;
mod outline;
mod spawn;

/// The client that is told about the others.
pub(crate) struct Viewer<'a> {
    /// Its own player.
    pub uuid: Uuid,
    /// The ID of its own entity.
    pub entity_id: i32,
    /// Its teams.
    pub board: &'a mut Board,
}

/// What the client has of a listed player and keeps until the entry is taken away.
#[derive(Debug)]
struct Listed {
    name: String,
    /// The skin that a plugin gave in place of the player's own.
    skin: Option<SignedSkin>,
}

/// What this client knows about the others.
#[derive(Debug, Default)]
pub(crate) struct Others {
    /// The players in the client's list, each with what its profile has.
    listed: BTreeMap<Uuid, Listed>,
    /// The chat session of each listed player that the client was told.
    sessions: BTreeMap<Uuid, Uuid>,
    /// Those of `listed` that are on other game instances of the proxy, as the client has them.
    elsewhere: BTreeMap<Uuid, TabListing>,
    /// The entities that the client shows: by kernel ID, its own ID and UUID.
    pub(super) shown: BTreeMap<u64, (i32, Uuid)>,
    /// The entities that mine, by kernel ID: the client's ID, to end their cracks with.
    mining: BTreeMap<u64, i32>,
    /// The NPCs that have a profile on the client, each with the name that it hides.
    pub(super) npcs: BTreeMap<Uuid, Option<String>>,
    glows: outline::Glows,
    /// By kernel ID. The kernel says when each ends.
    disguises: BTreeMap<u64, Arc<Disguise>>,
}

pub(crate) const fn game_type(mode: GameMode) -> GameType {
    match mode {
        GameMode::Survival => GameType::Survival,
        GameMode::Creative => GameType::Creative,
        GameMode::Adventure => GameType::Adventure,
        GameMode::Spectator => GameType::Spectator,
    }
}

impl Others {
    /// The client has its own entry from the join, so a change of it adds no profile.
    pub(crate) fn listed_self(&mut self, uuid: Uuid, account: String) {
        let name = account;
        self.listed_as(uuid, Listed { name, skin: None });
    }

    /// Notes what the client lists `uuid` with.
    fn listed_as(&mut self, uuid: Uuid, listed: Listed) {
        self.listed.insert(uuid, listed);
    }

    /// Removes every entity that the client shows, when no respawn does it.
    pub(crate) async fn remove_shown(
        &mut self,
        io: &mut Io<marker::Play>,
        board: &mut Board,
    ) -> Result<(), EdgeError> {
        self.forget_npcs(io, board).await?;
        let entities: Vec<_> = self.shown.values().map(|&(id, _)| VarInt(id)).collect();
        if !entities.is_empty() {
            let entity_ids = list(entities, "entities to remove")?;
            io.send(&RemoveEntities { entity_ids }).await?;
        }
        self.respawned();
        Ok(())
    }

    /// Removes the entities and the players in the list, but not the client's own.
    pub(crate) async fn clear(
        &mut self,
        io: &mut Io<marker::Play>,
        board: &mut Board,
        own: Uuid,
    ) -> Result<(), EdgeError> {
        self.remove_shown(io, board).await?;
        let listed: Vec<_> = self.listed.keys().copied().filter(|&u| u != own).collect();
        if !listed.is_empty() {
            let uuids = list(listed, "players to remove")?;
            io.send(&PlayerInfoRemove { profile_ids: uuids }).await?;
        }
        *self = Self::default();
        Ok(())
    }

    /// The client forgot every entity: it got a respawn.
    pub(crate) fn respawned(&mut self) {
        self.shown.clear();
        self.mining.clear();
        self.glows.respawned();
    }

    pub(crate) async fn apply(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        changes: Vec<Tracked>,
        viewer: Viewer<'_>,
    ) -> Result<(), EdgeError> {
        let mut viewer = viewer;
        for change in changes {
            match change {
                Tracked::List(entry) => self.list(io, ctx, *entry).await?,
                Tracked::Unlist(uuid) => self.unlist(io, ctx, uuid).await?,
                Tracked::Spawn(spawn) => self.spawn(io, ctx, &spawn, &mut viewer).await?,
                Tracked::Update(update) => self.update(io, ctx, &update).await?,
                Tracked::Waypoint(change) => waypoint::send(io, *change).await?,
                Tracked::Passengers { vehicle, riders } => {
                    self.seat(io, vehicle, &riders, viewer.entity_id).await?;
                }
                Tracked::Leash { id, holder } => self.leash(io, ctx, id, holder).await?,
                Tracked::Stance { uuid, stance } => {
                    // The client's own player is never among the shown ones.
                    if let Some(member) = ctx.roster.get(uuid) {
                        io.send(&data(ctx, member.entity_id, &stance.metadata())?)
                            .await?;
                    }
                }
                Tracked::Collect {
                    item,
                    collector,
                    amount,
                } => {
                    if let (Some(&(item, _)), Some(taker)) =
                        (self.shown.get(&item), ctx.roster.get(collector))
                        && !self.is_lifeless_player(collector)
                    {
                        gestures::collect(io, item, taker.entity_id, amount).await?;
                    }
                }
                change @ (Tracked::Equipment { .. }
                | Tracked::Attributes(..)
                | Tracked::Swing { .. }
                | Tracked::Turn { .. }
                | Tracked::Status { .. }) => {
                    self.gesture(io, ctx, change, viewer.entity_id).await?;
                }
                Tracked::Hurt { id, hurt } => {
                    self.hurt(io, ctx, id, &hurt, viewer.entity_id).await?;
                }
                Tracked::Cracks { id, block, stage } => {
                    self.cracks(io, id, block, stage).await?;
                }
                Tracked::Died(id) => {
                    if let Some(&(id, _)) = self.shown.get(&id) {
                        gestures::died(io, id).await?;
                    }
                }
                Tracked::Despawn(id) => self.despawn(io, id, viewer.board).await?,
                Tracked::Camera { player, target } => {
                    self.camera(io, ctx, player, target).await?;
                }
            }
        }
        Ok(())
    }

    /// The client keeps the ID under which it got cracks, to end them when the entity is
    /// gone from view.
    async fn cracks(
        &mut self,
        io: &mut Io<marker::Play>,
        id: u64,
        block: [i32; 3],
        stage: Option<u8>,
    ) -> Result<(), EdgeError> {
        let client = match stage {
            Some(_) => self.shown.get(&id).map(|&(client, _)| client),
            None => self.mining.remove(&id),
        };
        if let Some(client) = client {
            if stage.is_some() {
                self.mining.insert(id, client);
            }
            gestures::cracks(io, client, block, stage).await?;
        }
        Ok(())
    }

    /// Every client that shows the entity gets the same frames, built once.
    async fn update(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        update: &Arc<EntityUpdate>,
    ) -> Result<(), EdgeError> {
        let Some(&(id, _)) = self.shown.get(&update.id) else {
            return Ok(());
        };
        let disguised = self.update_disguised(io, ctx, id, update)?;
        if disguised.is_none() {
            let frames = ctx
                .updates
                .frame(update, || update_frames(ctx, id, update))
                .map_err(EdgeError::Setup)?;
            io.queue_frame(&frames);
        }
        io.flush().await?;
        let values = disguised.as_ref().unwrap_or(&update.metadata);
        self.keep_outline(io, ctx, update.id, values).await
    }

    async fn despawn(
        &mut self,
        io: &mut Io<marker::Play>,
        removed: u64,
        board: &mut Board,
    ) -> Result<(), EdgeError> {
        let Some((id, uuid)) = self.shown.remove(&removed) else {
            return Ok(());
        };
        self.glows.forget(removed);
        let entity_ids = PrefixedVec::new(vec![VarInt(id)])
            .map_err(|_| EdgeError::Setup("entity removal".into()))?;
        io.send(&RemoveEntities { entity_ids }).await?;
        self.forget_npc(io, uuid, board).await
    }
}
