//! The packets of one entity: its spawn, its updates and its riders.

use crate::model::{EntityUpdate, Metadata, MetadataValue, Moved};
use crate::protocol::generated::play::clientbound::{
    AddEntity, EntityPositionSync, MoveEntityPos, MoveEntityPosRot, MoveEntityRot, RotateHead,
    SetEntityData, SetEntityMotion,
};
use crate::protocol::generated::types::{PositionPath, Vec3d};
use crate::protocol::{
    Angle, Delta, LpVec3, MoveDelta, Movement, Terminated, Uuid, VarInt, marker,
};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::frames::Frames;
use crate::edge::states::values::value;

/// The entity data index of the visible skin parts of a player.
const SKIN_PARTS: u8 = 16;

/// Kernel IDs count up from 1, and so do the IDs that the edge gives to players: entities that
/// are not players take theirs from the upper half.
const OBJECT_IDS: i32 = 0x4000_0000;
/// The client IDs that each entity has, itself and its parts
/// ([ADR-2884](../../../../docs/adr/ADR-2884-the-ender-dragon-flies-and-is-hit-in-parts.md)).
///
/// `ponytail:` the IDs of two entities meet after 2^26 of them. Upgrade path: a table of
/// the IDs that a client shows.
const PART_IDS: i32 = 16;
const DRAGON_PARTS: i32 = 8;

/// The client's ID of an entity that is not a player: the same for every client.
pub(super) fn object_id(id: u64) -> i32 {
    let low = id.to_le_bytes();
    let spaced = i32::from_le_bytes([low[0], low[1], low[2], low[3]]).wrapping_mul(PART_IDS);
    OBJECT_IDS | (spaced & (OBJECT_IDS - 1))
}

/// The entity that the client ID `id` is a part of, and whether that part is its head
/// or neck. The client numbers the parts of an ender dragon after it, those two first.
pub(super) fn part_of(id: i32) -> Option<(i32, bool)> {
    let part = id & (PART_IDS - 1);
    (id & OBJECT_IDS != 0 && (1..=DRAGON_PARTS).contains(&part)).then(|| (id - part, part <= 2))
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
#[derive(Clone)]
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

fn add_packet(what: &Added) -> AddEntity {
    let [x, y, z] = what.position;
    let [dx, dy, dz] = what.velocity;
    let [yaw, pitch, head] = what.angles;
    AddEntity {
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
    }
}

pub(super) async fn add(io: &mut Io<marker::Play>, what: Added) -> Result<(), EdgeError> {
    io.send(&add_packet(&what)).await
}

/// The packets that add an entity with its data, framed once for every client that sees it
/// appear. A player also gets its skin layers.
pub(super) fn spawn_frames(
    ctx: &EdgeContext,
    mut what: Added,
    skin_parts: Option<u8>,
    mut metadata: Vec<Metadata>,
) -> Result<Vec<u8>, String> {
    if let Some(parts) = skin_parts {
        what.kind = ctx.settings.player_type;
        metadata.push(skin_layers(parts));
    }
    let mut frames = Frames::new(ctx);
    frames.push(&add_packet(&what));
    if !metadata.is_empty() {
        frames.push(&data(ctx, what.id, &metadata).map_err(|e| e.to_string())?);
    }
    Ok(frames.bytes)
}

fn skin_layers(parts: u8) -> Metadata {
    (SKIN_PARTS, MetadataValue::Byte(parts.cast_signed()))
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
    metadata.push(skin_layers(skin_parts));
    io.send(&data(ctx, id, &metadata)?).await
}

fn push_movement(frames: &mut Frames<'_>, entity_id: VarInt, movement: Moved) {
    match movement {
        Moved::Sync {
            position: [x, y, z],
            yaw,
            pitch,
            on_ground,
            ..
        } => frames.push(&EntityPositionSync {
            id: entity_id,
            position: PositionPath::Linear {
                end: Vec3d { x, y, z },
            },
            y_rot: yaw,
            x_rot: pitch,
            y_head_rot: yaw,
            on_ground,
        }),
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
                Some([yaw, pitch]) => frames.push(&MoveEntityPosRot {
                    entity_id,
                    delta,
                    y_rot: Angle(yaw),
                    x_rot: Angle(pitch),
                }),
                None => frames.push(&MoveEntityPos { entity_id, delta }),
            }
        }
        Moved::Rotate {
            rotation: [yaw, pitch],
            on_ground,
        } => frames.push(&MoveEntityRot {
            entity_id,
            on_ground,
            y_rot: Angle(yaw),
            x_rot: Angle(pitch),
        }),
    }
}

/// The framed packets of an update, in vanilla's order: velocity, movement, head, data.
pub(super) fn update_frames(
    ctx: &EdgeContext,
    id: i32,
    update: &EntityUpdate,
) -> Result<Vec<u8>, String> {
    let entity_id = VarInt(id);
    let mut frames = Frames::new(ctx);
    if let Some([x, y, z]) = update.velocity {
        let movement = LpVec3::from_xyz(x, y, z);
        frames.push(&SetEntityMotion {
            id: entity_id,
            movement,
        });
    }
    if let Some(movement) = update.movement {
        push_movement(&mut frames, entity_id, movement);
    }
    if let Some(head) = update.head_yaw {
        let y_head_rot = Angle(head);
        frames.push(&RotateHead {
            entity_id,
            y_head_rot,
        });
    }
    if !update.metadata.is_empty() {
        let metadata = data(ctx, id, &update.metadata).map_err(|e| e.to_string())?;
        frames.push(&metadata);
    }
    Ok(frames.bytes)
}
