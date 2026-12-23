//! Showing the other players: the tab list and the entities in view
//! ([ADR 0200](../../../../docs/adr/0200-player-visibility-and-game-modes.md)).

use std::collections::{BTreeMap, BTreeSet};

use orewyn_model::{GameMode, Stance, Tracked};
use orewyn_protocol::generated::play::clientbound::{
    EntityPositionSync, PlayerInfoRemove, PlayerInfoUpdate, RemoveEntities, RotateHead,
    SetEntityData,
};
use orewyn_protocol::generated::types::{
    GameType, PlayerInfoAdd, PlayerInfoEntry, PositionPath, Vec3d,
};
use orewyn_protocol::{Masked, MaskedVec, PrefixedVec, Uuid, VarInt, marker};

use super::entity::{add_entity, add_falling, angle, data, stance_data};
use crate::context::EdgeContext;
use crate::error::EdgeError;
use crate::io::Io;

/// What this client knows about the others.
#[derive(Debug, Default)]
pub(crate) struct Others {
    listed: BTreeSet<Uuid>,
    /// The entity ID of each player that the client shows.
    pub(super) shown: BTreeMap<Uuid, i32>,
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
                Tracked::Spawn {
                    uuid,
                    position,
                    rotation,
                    stance,
                } => {
                    self.spawn(io, ctx, uuid, position, rotation, stance)
                        .await?;
                }
                Tracked::SpawnFalling {
                    uuid,
                    state,
                    position,
                    velocity,
                } => {
                    let id = ctx.entity_id();
                    add_falling(io, ctx, (id, uuid), state, (position, velocity)).await?;
                    self.shown.insert(uuid, id);
                }
                Tracked::SpawnNpc {
                    uuid,
                    look,
                    position,
                    rotation,
                    stance,
                } => {
                    self.spawn_npc(io, ctx, uuid, &look, (position, rotation, stance))
                        .await?;
                }
                Tracked::Move {
                    uuid,
                    position,
                    rotation,
                    on_ground,
                } => {
                    self.moved(io, uuid, position, rotation, on_ground).await?;
                }
                Tracked::Stance { uuid, stance } => {
                    // The client's own player is never among the shown ones.
                    let own = || ctx.roster.get(uuid).map(|m| m.entity_id);
                    if let Some(id) = self.shown.get(&uuid).copied().or_else(own) {
                        io.send(&SetEntityData {
                            id: VarInt(id),
                            values: data(stance_data(stance))?,
                        })
                        .await?;
                    }
                }
                Tracked::Despawn(uuid) => {
                    if let Some(id) = self.shown.remove(&uuid) {
                        let entity_ids = PrefixedVec::new(vec![VarInt(id)])
                            .map_err(|_| EdgeError::Setup("entity removal".into()))?;
                        io.send(&RemoveEntities { entity_ids }).await?;
                    }
                    self.forget_npc(io, uuid).await?;
                }
            }
        }
        Ok(())
    }

    async fn moved(
        &self,
        io: &mut Io<marker::Play>,
        uuid: Uuid,
        [x, y, z]: [f64; 3],
        [yaw, pitch]: [f32; 2],
        on_ground: bool,
    ) -> Result<(), EdgeError> {
        let Some(&id) = self.shown.get(&uuid) else {
            return Ok(());
        };
        io.send(&EntityPositionSync {
            id: VarInt(id),
            position: PositionPath::Linear {
                end: Vec3d { x, y, z },
            },
            y_rot: yaw,
            x_rot: pitch,
            y_head_rot: yaw,
            on_ground,
        })
        .await?;
        io.send(&RotateHead {
            entity_id: VarInt(id),
            y_head_rot: angle(yaw),
        })
        .await?;
        Ok(())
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
            let wire = crate::states::login::wire_profile(&member.profile);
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

    async fn spawn(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        uuid: Uuid,
        position: [f64; 3],
        rotation: [f32; 2],
        stance: Stance,
    ) -> Result<(), EdgeError> {
        let Some(member) = ctx.roster.get(uuid) else {
            return Ok(());
        };
        let at = (position, rotation, stance);
        add_entity(io, ctx, member.entity_id, uuid, member.skin_parts, at).await?;
        self.shown.insert(uuid, member.entity_id);
        Ok(())
    }
}
