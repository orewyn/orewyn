//! Showing the other players: the tab list and the entities in view
//! ([ADR 0200](../../../../docs/adr/0200-player-visibility-and-game-modes.md)).

use std::collections::{BTreeMap, BTreeSet};

use loam_model::{GameMode, Stance, Tracked};
use loam_protocol::generated::play::clientbound::{
    AddEntity, EntityPositionSync, PlayerInfoRemove, PlayerInfoUpdate, RemoveEntities, RotateHead,
    SetEntityData,
};
use loam_protocol::generated::types::{
    EntityDataValue, GameType, PlayerInfoAdd, PlayerInfoEntry, Pose, PositionPath, Vec3d,
};
use loam_protocol::{
    Angle, LpVec3, Masked, MaskedVec, PrefixedVec, Terminated, Uuid, VarInt, marker,
};

use crate::context::EdgeContext;
use crate::error::EdgeError;
use crate::io::Io;

/// Entity data indexes: the shared flags, the pose and the visible skin parts.
const FLAGS: u8 = 0;
const POSE: u8 = 6;
const SKIN_PARTS: u8 = 16;

/// What this client knows about the others.
#[derive(Debug, Default)]
pub(crate) struct Others {
    listed: BTreeSet<Uuid>,
    /// The entity ID of each player that the client shows.
    shown: BTreeMap<Uuid, i32>,
}

pub(crate) const fn game_type(mode: GameMode) -> GameType {
    match mode {
        GameMode::Survival => GameType::Survival,
        GameMode::Creative => GameType::Creative,
        GameMode::Adventure => GameType::Adventure,
        GameMode::Spectator => GameType::Spectator,
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "an angle in 256ths of a turn wraps"
)]
fn angle(degrees: f32) -> Angle {
    Angle((degrees.rem_euclid(360.0) * (256.0 / 360.0)) as u32 as u8)
}

fn data(
    entries: Vec<(u8, EntityDataValue)>,
) -> Result<Terminated<EntityDataValue, 255, 256>, EdgeError> {
    Terminated::new(entries).ok_or_else(|| EdgeError::Setup("entity data".into()))
}

fn stance_data(s: Stance) -> Vec<(u8, EntityDataValue)> {
    let flags = i8::from(s.sneaking) << 1
        | i8::from(s.sprinting) << 3
        | i8::from(s.swimming) << 4
        | if s.gliding { i8::MIN } else { 0 };
    let pose = if s.gliding {
        Pose::FallFlying
    } else if s.swimming {
        Pose::Swimming
    } else if s.sneaking {
        Pose::Crouching
    } else {
        Pose::Standing
    };
    vec![
        (FLAGS, EntityDataValue::Byte { value: flags }),
        (POSE, EntityDataValue::Pose { value: pose }),
    ]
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
                Tracked::Move {
                    uuid,
                    position: [x, y, z],
                    rotation: [yaw, pitch],
                    on_ground,
                } => {
                    if let Some(&id) = self.shown.get(&uuid) {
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
                    }
                }
                Tracked::Stance { uuid, stance } => {
                    if let Some(&id) = self.shown.get(&uuid) {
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
                }
            }
        }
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
        [x, y, z]: [f64; 3],
        [yaw, pitch]: [f32; 2],
        stance: Stance,
    ) -> Result<(), EdgeError> {
        let Some(member) = ctx.roster.get(uuid) else {
            return Ok(());
        };
        let id = VarInt(member.entity_id);
        io.send(&AddEntity {
            id,
            uuid,
            entity_type: VarInt(ctx.settings.player_type),
            x,
            y,
            z,
            movement: LpVec3::default(),
            x_rot: angle(pitch),
            y_rot: angle(yaw),
            y_head_rot: angle(yaw),
            data: VarInt(0),
        })
        .await?;
        let mut values = stance_data(stance);
        values.push((
            SKIN_PARTS,
            EntityDataValue::Byte {
                value: member.skin_parts.cast_signed(),
            },
        ));
        io.send(&SetEntityData {
            id,
            values: data(values)?,
        })
        .await?;
        self.shown.insert(uuid, member.entity_id);
        Ok(())
    }
}
