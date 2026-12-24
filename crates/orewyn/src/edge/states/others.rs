//! Showing others: the tab list and the entities in view
//! ([ADR 0665](../../../../docs/adr/0665-tracking-in-the-tick.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::model::{EntityLook, EntitySpawn, EntityUpdate, GameMode, Tracked};
use crate::protocol::generated::play::clientbound::{PlayerInfoRemove, RemoveEntities};
use crate::protocol::generated::types::GameType;
use crate::protocol::{PrefixedVec, Uuid, VarInt, marker};

use super::board::Board;
use super::entity::{Added, add, add_player, data, object_id, update_frames};
use super::{gestures, waypoint};
use crate::edge::{context::EdgeContext, error::EdgeError, io::Io};

mod list;
mod outline;

/// The client that is told about the others.
pub(crate) struct Viewer<'a> {
    /// Its own player.
    pub uuid: Uuid,
    /// The ID of its own entity.
    pub entity_id: i32,
    /// Its teams.
    pub board: &'a mut Board,
}

/// What this client knows about the others.
#[derive(Debug, Default)]
pub(crate) struct Others {
    listed: BTreeSet<Uuid>,
    /// The entities that the client shows: by kernel ID, its own ID and UUID.
    pub(super) shown: BTreeMap<u64, (i32, Uuid)>,
    /// The entities that mine, by kernel ID: the client's ID, to end their cracks with.
    mining: BTreeMap<u64, i32>,
    /// The NPCs that have a profile on the client, each with the name that it hides.
    pub(super) npcs: BTreeMap<Uuid, Option<String>>,
    glows: outline::Glows,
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
    pub(crate) fn listed_self(&mut self, uuid: Uuid) {
        self.listed.insert(uuid);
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
                Tracked::Unlist(uuid) => {
                    if self.listed.remove(&uuid) {
                        let profile_ids = PrefixedVec::new(vec![uuid])
                            .map_err(|_| EdgeError::Setup("tab list removal".into()))?;
                        io.send(&PlayerInfoRemove { profile_ids }).await?;
                    }
                }
                Tracked::Spawn(spawn) => self.spawn(io, ctx, *spawn, &mut viewer).await?,
                Tracked::Update(update) => self.update(io, ctx, &update).await?,
                Tracked::Waypoint(change) => waypoint::send(io, *change).await?,
                Tracked::Passengers { vehicle, riders } => {
                    self.seat(io, vehicle, &riders).await?;
                }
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
                    {
                        gestures::collect(io, item, taker.entity_id, amount).await?;
                    }
                }
                change @ (Tracked::Equipment { .. }
                | Tracked::Swing { .. }
                | Tracked::Turn { .. }
                | Tracked::Status { .. }) => self.gesture(io, ctx, change).await?,
                Tracked::Hurt { id, hurt } => {
                    self.hurt(io, ctx, id, &hurt, viewer.entity_id).await?;
                }
                Tracked::Cracks { id, block, stage } => {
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

    /// What an entity that the client shows holds, wears or does; nothing for another.
    async fn gesture(
        &self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        change: Tracked,
    ) -> Result<(), EdgeError> {
        match change {
            Tracked::Equipment { id, slots } => {
                if let Some(id) = self.shown_id(id) {
                    gestures::equip(io, ctx, id, &slots).await?;
                }
            }
            Tracked::Swing { id, hand } => {
                if let Some(id) = self.shown_id(id) {
                    gestures::swing(io, id, hand).await?;
                }
            }
            Tracked::Turn { id, yaw, pitch } => {
                if let Some(id) = self.shown_id(id) {
                    gestures::turn(io, id, yaw, pitch).await?;
                }
            }
            Tracked::Status { id, event } => {
                if let Some(id) = self.shown_id(id) {
                    gestures::status(io, id, event).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    async fn spawn(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        spawn: EntitySpawn,
        viewer: &mut Viewer<'_>,
    ) -> Result<(), EdgeError> {
        let mut added = Added {
            id: object_id(spawn.id),
            uuid: spawn.uuid,
            kind: 0,
            data: 0,
            position: spawn.position,
            velocity: spawn.velocity,
            angles: [spawn.yaw, spawn.pitch, spawn.head_yaw],
        };
        let values;
        let id = match spawn.look {
            EntityLook::Player(stance) => {
                // A player that left again has no profile to show.
                let Some(member) = ctx.roster.get(spawn.uuid) else {
                    return Ok(());
                };
                added.id = member.entity_id;
                add_player(io, ctx, added, member.skin_parts, stance.metadata()).await?;
                values = stance.metadata();
                member.entity_id
            }
            EntityLook::Npc(look, stance) => {
                self.list_npc(io, ctx, spawn.uuid, &look, viewer).await?;
                let id = added.id;
                add_player(io, ctx, added, look.skin_parts, stance.metadata()).await?;
                values = stance.metadata();
                id
            }
            EntityLook::Object {
                kind,
                data: number,
                metadata,
            } => {
                (added.kind, added.data) = (i32::from(kind), number);
                let id = added.id;
                add(io, added).await?;
                if !metadata.is_empty() {
                    io.send(&data(ctx, id, &metadata)?).await?;
                }
                values = metadata;
                id
            }
        };
        self.shown.insert(spawn.id, (id, spawn.uuid));
        self.outline_spawned(io, ctx, spawn.id, &values).await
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
        let frames = ctx
            .updates
            .frame(update, || update_frames(ctx, id, update))
            .map_err(EdgeError::Setup)?;
        io.queue_frame(&frames);
        io.flush().await?;
        self.keep_outline(io, ctx, update.id, &update.metadata)
            .await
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
