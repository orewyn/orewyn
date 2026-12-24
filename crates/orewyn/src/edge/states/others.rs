//! Showing others: the tab list and the entities in view
//! ([ADR 0665](../../../../docs/adr/0665-tracking-in-the-tick.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::model::{EntityLook, EntitySpawn, EntityUpdate, GameMode, Tracked};
use crate::protocol::generated::play::clientbound::{
    PlayerInfoRemove, PlayerInfoUpdate, RemoveEntities, SetPassengers,
};
use crate::protocol::generated::types::{GameType, PlayerInfoAdd, PlayerInfoEntry};
use crate::protocol::{Masked, MaskedVec, PrefixedVec, Uuid, VarInt, marker};

use super::entity::{Added, add, add_player, data, object_id, update_frames};
use super::gestures;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// What this client knows about the others.
#[derive(Debug, Default)]
pub(crate) struct Others {
    listed: BTreeSet<Uuid>,
    /// The entities that the client shows: by kernel ID, its own ID and UUID.
    shown: BTreeMap<u64, (i32, Uuid)>,
    /// The entities that mine, by kernel ID: the client's ID, to end their cracks with.
    mining: BTreeMap<u64, i32>,
    /// The NPCs that have a profile on the client.
    pub(super) npcs: BTreeSet<Uuid>,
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
    /// The client forgot every entity: it got a respawn.
    pub(crate) fn respawned(&mut self) {
        self.shown.clear();
        self.mining.clear();
    }

    pub(crate) async fn apply(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        changes: Vec<Tracked>,
    ) -> Result<(), EdgeError> {
        for change in changes {
            match change {
                Tracked::List { uuid, mode } => self.list(io, ctx, uuid, mode).await?,
                Tracked::Unlist(uuid) => {
                    if self.listed.remove(&uuid) {
                        let profile_ids = PrefixedVec::new(vec![uuid])
                            .map_err(|_| EdgeError::Setup("tab list removal".into()))?;
                        io.send(&PlayerInfoRemove { profile_ids }).await?;
                    }
                }
                Tracked::Spawn(spawn) => self.spawn(io, ctx, *spawn).await?,
                Tracked::Update(update) => self.update(io, ctx, &update).await?,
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
                Tracked::Equipment { id, slots } => {
                    if let Some(&(id, _)) = self.shown.get(&id) {
                        gestures::equip(io, ctx, id, &slots).await?;
                    }
                }
                Tracked::Swing { id, hand } => {
                    if let Some(&(id, _)) = self.shown.get(&id) {
                        gestures::swing(io, id, hand).await?;
                    }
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
                Tracked::Despawn(id) => self.despawn(io, id).await?,
            }
        }
        Ok(())
    }

    /// The ID on this client of the player or NPC with `uuid`.
    pub(super) fn entity_of(&self, ctx: &EdgeContext, uuid: Uuid) -> Option<i32> {
        // A player's own entity is never among the shown ones.
        let member = ctx.roster.get(uuid).map(|m| m.entity_id);
        member.or_else(|| {
            let mut shown = self.shown.values();
            shown.find(|(_, u)| *u == uuid).map(|&(id, _)| id)
        })
    }

    async fn spawn(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        spawn: EntitySpawn,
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
        let id = match spawn.look {
            EntityLook::Player(stance) => {
                // A player that left again has no profile to show.
                let Some(member) = ctx.roster.get(spawn.uuid) else {
                    return Ok(());
                };
                added.id = member.entity_id;
                add_player(io, ctx, added, member.skin_parts, stance.metadata()).await?;
                member.entity_id
            }
            EntityLook::Npc(look, stance) => {
                self.list_npc(io, spawn.uuid, &look).await?;
                let id = added.id;
                add_player(io, ctx, added, look.skin_parts, stance.metadata()).await?;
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
                id
            }
        };
        self.shown.insert(spawn.id, (id, spawn.uuid));
        Ok(())
    }

    /// Every client that shows the entity gets the same frames, built once.
    async fn update(
        &self,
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
        io.flush().await
    }

    async fn seat(
        &self,
        io: &mut Io<marker::Play>,
        vehicle: u64,
        riders: &[u64],
    ) -> Result<(), EdgeError> {
        let Some(&(vehicle, _)) = self.shown.get(&vehicle) else {
            return Ok(());
        };
        let known = |id: &u64| self.shown.get(id).map(|&(id, _)| VarInt(id));
        let passengers = PrefixedVec::new(riders.iter().filter_map(known).collect())
            .map_err(|_| EdgeError::Setup("passengers".into()))?;
        io.send(&SetPassengers {
            vehicle: VarInt(vehicle),
            passengers,
        })
        .await
    }

    async fn despawn(&mut self, io: &mut Io<marker::Play>, id: u64) -> Result<(), EdgeError> {
        let Some((id, uuid)) = self.shown.remove(&id) else {
            return Ok(());
        };
        let entity_ids = PrefixedVec::new(vec![VarInt(id)])
            .map_err(|_| EdgeError::Setup("entity removal".into()))?;
        io.send(&RemoveEntities { entity_ids }).await?;
        self.forget_npc(io, uuid).await
    }

    async fn list(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        uuid: Uuid,
        mode: GameMode,
    ) -> Result<(), EdgeError> {
        let new = !self.listed.contains(&uuid);
        let add_player = if new {
            // A player that left again has no profile to add.
            let Some(member) = ctx.roster.get(uuid) else {
                return Ok(());
            };
            let wire = crate::edge::states::login::wire_profile(&member.profile);
            Some(PlayerInfoAdd {
                name: wire.name,
                properties: wire.properties,
            })
        } else {
            None
        };
        let entry = PlayerInfoEntry {
            profile_id: uuid,
            listed: new.then_some(true),
            add_player,
            chat_session: None,
            game_mode: Some(game_type(mode)),
            latency: None,
            display_name: None,
            list_order: None,
            show_hat: None,
        };
        let entries = MaskedVec::new(entry.mask(), vec![entry])
            .ok_or_else(|| EdgeError::Setup("tab list entry".into()))?;
        io.send(&PlayerInfoUpdate { entries }).await?;
        self.listed.insert(uuid);
        Ok(())
    }
}
