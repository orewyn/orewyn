//! The packets of one entity: its spawn, its updates and its riders.

use crate::model::{EntityUpdate, Metadata, MetadataValue, Moved, Pose as ModelPose};
use crate::protocol::generated::play::clientbound::{
    AddEntity, EntityPositionSync, MoveEntityPos, MoveEntityPosRot, MoveEntityRot, RotateHead,
    SetEntityData, SetEntityMotion,
};
use crate::protocol::generated::types::{
    EntityDataValue, Pose, PositionPath, Quaternion, Vec3d, Vec3f,
};
use crate::protocol::{
    Angle, Delta, Encode, LpVec3, MoveDelta, Movement, Packet, Terminated, Uuid, VarInt, marker,
};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::items::wire;
use crate::edge::states::world::component;

/// The entity data index of the visible skin parts of a player.
const SKIN_PARTS: u8 = 16;

/// Kernel IDs count up from 1, and so do the IDs that the edge gives to players: entities that
/// are not players take theirs from the upper half.
const OBJECT_IDS: i32 = 0x4000_0000;

/// The client's ID of an entity that is not a player: the same for every client.
pub(super) fn object_id(id: u64) -> i32 {
    let low = id.to_le_bytes();
    OBJECT_IDS | (i32::from_le_bytes([low[0], low[1], low[2], low[3]]) & (OBJECT_IDS - 1))
}

fn value(ctx: &EdgeContext, value: &MetadataValue) -> Result<EntityDataValue, EdgeError> {
    Ok(match *value {
        MetadataValue::Byte(value) => EntityDataValue::Byte { value },
        MetadataValue::Int(value) => EntityDataValue::Int {
            value: VarInt(value),
        },
        MetadataValue::Float(value) => EntityDataValue::Float { value },
        MetadataValue::Bool(value) => EntityDataValue::Boolean { value },
        MetadataValue::Item(ref stack) => EntityDataValue::ItemStack {
            value: wire(&ctx.components, Some(stack)),
        },
        MetadataValue::Pose(pose) => EntityDataValue::Pose {
            value: match pose {
                ModelPose::Standing => Pose::Standing,
                ModelPose::FallFlying => Pose::FallFlying,
                ModelPose::Swimming => Pose::Swimming,
                ModelPose::Crouching => Pose::Crouching,
            },
        },
        MetadataValue::Text(ref text) => EntityDataValue::Component {
            value: component(text)?,
        },
        MetadataValue::BlockState(state) => EntityDataValue::BlockState {
            value: VarInt(state),
        },
        MetadataValue::Vector([x, y, z]) => EntityDataValue::Vector3 {
            value: Vec3f { x, y, z },
        },
        MetadataValue::Quaternion([x, y, z, w]) => EntityDataValue::Quaternion {
            value: Quaternion { x, y, z, w },
        },
    })
}

pub(super) fn data(
    ctx: &EdgeContext,
    id: i32,
    entries: &[Metadata],
) -> Result<SetEntityData, EdgeError> {
    let values = entries
        .iter()
        .map(|(i, v)| Ok((*i, value(ctx, v)?)))
        .collect::<Result<_, EdgeError>>()?;
    Ok(SetEntityData {
        id: VarInt(id),
        values: Terminated::new(values).ok_or_else(|| EdgeError::Setup("entity data".into()))?,
    })
}

/// What an `add_entity` packet says.
pub(super) struct Added {
    pub id: i32,
    pub uuid: Uuid,
    pub kind: i32,
    pub data: i32,
    pub position: [f64; 3],
    pub velocity: [f64; 3],
    /// Packed yaw, pitch and head yaw.
    pub angles: [u8; 3],
}

pub(super) async fn add(io: &mut Io<marker::Play>, what: Added) -> Result<(), EdgeError> {
    let [x, y, z] = what.position;
    let [dx, dy, dz] = what.velocity;
    let [yaw, pitch, head] = what.angles;
    io.send(&AddEntity {
        id: VarInt(what.id),
        uuid: what.uuid,
        entity_type: VarInt(what.kind),
        x,
        y,
        z,
        movement: LpVec3::from_xyz(dx, dy, dz),
        x_rot: Angle(pitch),
        y_rot: Angle(yaw),
        y_head_rot: Angle(head),
        data: VarInt(what.data),
    })
    .await
}

/// Adds a player entity, of a player or of an NPC, with its skin layers and stance.
pub(super) async fn add_player(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    mut what: Added,
    skin_parts: u8,
    mut metadata: Vec<Metadata>,
) -> Result<(), EdgeError> {
    what.kind = ctx.settings.player_type;
    let id = what.id;
    add(io, what).await?;
    metadata.push((SKIN_PARTS, MetadataValue::Byte(skin_parts.cast_signed())));
    io.send(&data(ctx, id, &metadata)?).await
}

fn push<P: Packet + Encode>(ctx: &EdgeContext, frames: &mut Vec<u8>, packet: &P) {
    let mut payload = Vec::new();
    crate::edge::io::payload_into(&mut payload, packet);
    let threshold = ctx.settings.compression;
    let threshold = threshold.map(|t| usize::try_from(t).unwrap_or(usize::MAX));
    frames.extend(crate::net::frame::encode(&payload, threshold));
}

fn push_movement(ctx: &EdgeContext, frames: &mut Vec<u8>, entity_id: VarInt, movement: Moved) {
    match movement {
        Moved::Sync {
            position: [x, y, z],
            yaw,
            pitch,
            on_ground,
            ..
        } => push(
            ctx,
            frames,
            &EntityPositionSync {
                id: entity_id,
                position: PositionPath::Linear {
                    end: Vec3d { x, y, z },
                },
                y_rot: yaw,
                x_rot: pitch,
                y_head_rot: yaw,
                on_ground,
            },
        ),
        Moved::Delta {
            delta: [x, y, z],
            rotation,
            on_ground,
        } => {
            let delta = MoveDelta {
                on_ground,
                movement: Movement::Linear(Delta { x, y, z }),
            };
            match rotation {
                Some([yaw, pitch]) => push(
                    ctx,
                    frames,
                    &MoveEntityPosRot {
                        entity_id,
                        delta,
                        y_rot: Angle(yaw),
                        x_rot: Angle(pitch),
                    },
                ),
                None => push(ctx, frames, &MoveEntityPos { entity_id, delta }),
            }
        }
        Moved::Rotate {
            rotation: [yaw, pitch],
            on_ground,
        } => push(
            ctx,
            frames,
            &MoveEntityRot {
                entity_id,
                on_ground,
                y_rot: Angle(yaw),
                x_rot: Angle(pitch),
            },
        ),
    }
}

/// The framed packets of an update, in vanilla's order: velocity, movement, head, data.
pub(super) fn update_frames(
    ctx: &EdgeContext,
    id: i32,
    update: &EntityUpdate,
) -> Result<Vec<u8>, String> {
    let entity_id = VarInt(id);
    let mut frames = Vec::new();
    if let Some([x, y, z]) = update.velocity {
        let movement = LpVec3::from_xyz(x, y, z);
        push(
            ctx,
            &mut frames,
            &SetEntityMotion {
                id: entity_id,
                movement,
            },
        );
    }
    if let Some(movement) = update.movement {
        push_movement(ctx, &mut frames, entity_id, movement);
    }
    if let Some(head) = update.head_yaw {
        let y_head_rot = Angle(head);
        push(
            ctx,
            &mut frames,
            &RotateHead {
                entity_id,
                y_head_rot,
            },
        );
    }
    if !update.metadata.is_empty() {
        let metadata = data(ctx, id, &update.metadata).map_err(|e| e.to_string())?;
        push(ctx, &mut frames, &metadata);
    }
    Ok(frames)
}
