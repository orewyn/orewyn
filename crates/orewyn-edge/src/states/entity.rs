//! The packets of one player entity, of a player or of an NPC.

use orewyn_model::Stance;
use orewyn_protocol::generated::play::clientbound::{AddEntity, SetEntityData};
use orewyn_protocol::generated::types::{EntityDataValue, Pose};
use orewyn_protocol::{Angle, LpVec3, Terminated, Uuid, VarInt, marker};

use crate::context::EdgeContext;
use crate::error::EdgeError;
use crate::io::Io;

/// Entity data indexes: the shared flags, the pose and the visible skin parts.
const FLAGS: u8 = 0;
const POSE: u8 = 6;
const SKIN_PARTS: u8 = 16;

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "an angle in 256ths of a turn wraps"
)]
pub(super) fn angle(degrees: f32) -> Angle {
    Angle((degrees.rem_euclid(360.0) * (256.0 / 360.0)) as u32 as u8)
}

pub(super) fn data(
    entries: Vec<(u8, EntityDataValue)>,
) -> Result<Terminated<EntityDataValue, 255, 256>, EdgeError> {
    Terminated::new(entries).ok_or_else(|| EdgeError::Setup("entity data".into()))
}

pub(super) fn stance_data(s: Stance) -> Vec<(u8, EntityDataValue)> {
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

/// Adds a falling block, which the client then moves by itself.
pub(super) async fn add_falling(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    (entity_id, uuid): (i32, Uuid),
    state: u32,
    ([x, y, z], [dx, dy, dz]): ([f64; 3], [f64; 3]),
) -> Result<(), EdgeError> {
    io.send(&AddEntity {
        id: VarInt(entity_id),
        uuid,
        entity_type: VarInt(ctx.settings.falling_block_type),
        x,
        y,
        z,
        movement: LpVec3::from_xyz(dx, dy, dz),
        x_rot: angle(0.0),
        y_rot: angle(0.0),
        y_head_rot: angle(0.0),
        data: VarInt(i32::try_from(state).map_err(|_| EdgeError::Setup("block state".into()))?),
    })
    .await?;
    Ok(())
}

/// Adds a player entity, of a player or of an NPC, with its stance and skin layers.
pub(super) async fn add_entity(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    entity_id: i32,
    uuid: Uuid,
    skin_parts: u8,
    ([x, y, z], [yaw, pitch], stance): ([f64; 3], [f32; 2], Stance),
) -> Result<(), EdgeError> {
    let id = VarInt(entity_id);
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
            value: skin_parts.cast_signed(),
        },
    ));
    io.send(&SetEntityData {
        id,
        values: data(values)?,
    })
    .await?;
    Ok(())
}
