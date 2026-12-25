//! One value of an entity's synchronised data, as the wire has it.

use crate::model::{Hooked, MetadataValue, Pose as ModelPose};
use crate::protocol::IdOr;
use crate::protocol::VarInt;
use crate::protocol::generated::types::{BlockFace, EntityDataValue, Pose, Quaternion, Vec3f};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::states::entity::object_id;
use crate::edge::states::items::wire;
use crate::edge::states::world::component;

fn direction(face: u8) -> BlockFace {
    match face {
        0 => BlockFace::Down,
        1 => BlockFace::Up,
        2 => BlockFace::North,
        3 => BlockFace::South,
        4 => BlockFace::West,
        _ => BlockFace::East,
    }
}

pub(super) fn value(
    ctx: &EdgeContext,
    value: &MetadataValue,
) -> Result<EntityDataValue, EdgeError> {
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
                ModelPose::Sleeping => Pose::Sleeping,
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
        MetadataValue::Rotations([x, y, z]) => EntityDataValue::Rotations {
            value: Vec3f { x, y, z },
        },
        MetadataValue::OptionalPos(at) => EntityDataValue::OptionalBlockPos {
            value: at.and_then(|[x, y, z]| crate::protocol::Position::new(x, y, z).ok()),
        },
        // 0 is nothing, else the entity ID plus 1.
        MetadataValue::Hooked(hooked) => EntityDataValue::Int {
            value: VarInt(match hooked {
                None => 0,
                Some(Hooked::Object(id)) => object_id(id) + 1,
                Some(Hooked::Player(uuid)) => ctx.roster.get(uuid).map_or(0, |m| m.entity_id + 1),
            }),
        },
        // 0 is nobody, else the entity ID plus 1.
        MetadataValue::AttachedTo(uuid) => EntityDataValue::OptionalUnsignedInt {
            value: VarInt(ctx.roster.get(uuid).map_or(0, |m| m.entity_id + 1)),
        },
        MetadataValue::Direction(face) => EntityDataValue::Direction {
            value: direction(face),
        },
        MetadataValue::Tint(color) => EntityDataValue::Particle {
            value: crate::protocol::generated::types::Particle::EntityEffect {
                color: color.cast_signed(),
            },
        },
        MetadataValue::EffectParticles { shown, faint } => EntityDataValue::Particles {
            value: super::status_effects::particles(shown, faint),
        },
        MetadataValue::Painting(ref name) => EntityDataValue::PaintingVariant {
            value: IdOr::Id(ctx.sync.painting_variant(name)),
        },
    })
}
