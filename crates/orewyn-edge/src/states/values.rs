//! One value of an entity's synchronised data, as the wire has it.

use crate::model::{Hooked, MetadataValue, Pose as ModelPose, VariantRegistry};
use crate::protocol::IdOr;
use crate::protocol::generated::types::{
    BlockFace, DyeColor, EntityDataValue, HumanoidArm, Pose, Quaternion, Vec3f, VillagerData,
};
use crate::protocol::{Decode, VarInt, VarLong};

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

fn dye(color: u8) -> EntityDataValue {
    // A colour is one byte as a VarInt, and there are 16.
    let value = DyeColor::decode(&mut [color].as_slice()).unwrap_or(DyeColor::White);
    EntityDataValue::DyeColor { value }
}

/// The number of what a mob does, or of its stage.
fn of_state(value: &MetadataValue) -> EntityDataValue {
    let number = |state: &u8| VarInt((*state).into());
    match value {
        MetadataValue::ArmadilloState(s) => EntityDataValue::ArmadilloState { value: number(s) },
        MetadataValue::CopperGolemState(s) => {
            EntityDataValue::CopperGolemState { value: number(s) }
        }
        MetadataValue::WeatheringCopperState(s) => {
            EntityDataValue::WeatheringCopperState { value: number(s) }
        }
        MetadataValue::SnifferState(s) => EntityDataValue::SnifferState { value: number(s) },
        _ => EntityDataValue::Int { value: VarInt(0) },
    }
}

fn arm(right: bool) -> EntityDataValue {
    let value = if right {
        HumanoidArm::Right
    } else {
        HumanoidArm::Left
    };
    EntityDataValue::HumanoidArm { value }
}

fn wire_pose(pose: ModelPose) -> Pose {
    match pose {
        ModelPose::Standing => Pose::Standing,
        ModelPose::FallFlying => Pose::FallFlying,
        ModelPose::Swimming => Pose::Swimming,
        ModelPose::Crouching => Pose::Crouching,
        ModelPose::Sleeping => Pose::Sleeping,
        ModelPose::SpinAttack => Pose::SpinAttack,
        ModelPose::LongJumping => Pose::LongJumping,
        ModelPose::Dying => Pose::Dying,
        ModelPose::Croaking => Pose::Croaking,
        ModelPose::UsingTongue => Pose::UsingTongue,
        ModelPose::Sitting => Pose::Sitting,
        ModelPose::Roaring => Pose::Roaring,
        ModelPose::Sniffing => Pose::Sniffing,
        ModelPose::Emerging => Pose::Emerging,
        ModelPose::Digging => Pose::Digging,
        ModelPose::Sliding => Pose::Sliding,
        ModelPose::Shooting => Pose::Shooting,
        ModelPose::Inhaling => Pose::Inhaling,
    }
}

fn variant(ctx: &EdgeContext, registry: VariantRegistry, name: &str) -> EntityDataValue {
    let value = VarInt(ctx.sync.entry(registry.id(), name));
    match registry {
        VariantRegistry::Cat => EntityDataValue::CatVariant { value },
        VariantRegistry::Chicken => EntityDataValue::ChickenVariant { value },
        VariantRegistry::Cow => EntityDataValue::CowVariant { value },
        VariantRegistry::Frog => EntityDataValue::FrogVariant { value },
        VariantRegistry::Pig => EntityDataValue::PigVariant { value },
        VariantRegistry::Wolf => EntityDataValue::WolfVariant { value },
        VariantRegistry::ZombieNautilus => EntityDataValue::ZombieNautilusVariant { value },
    }
}

fn villager(kind: u8, profession: u8, level: u8) -> EntityDataValue {
    EntityDataValue::VillagerData {
        value: VillagerData {
            villager_type: VarInt(kind.into()),
            profession: VarInt(profession.into()),
            level: VarInt(level.into()),
        },
    }
}

/// A text, or plain words such as a command.
fn words(value: &MetadataValue) -> Result<EntityDataValue, EdgeError> {
    Ok(match value {
        MetadataValue::OptionalText(text) => EntityDataValue::OptionalComponent {
            value: Some(component(text)?),
        },
        MetadataValue::Text(text) => EntityDataValue::Component {
            value: component(text)?,
        },
        MetadataValue::String(text) => EntityDataValue::String {
            value: crate::protocol::BoundedString::truncated(text),
        },
        _ => EntityDataValue::OptionalComponent { value: None },
    })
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
        MetadataValue::Long(value) => EntityDataValue::Long {
            value: VarLong(value),
        },
        MetadataValue::Float(value) => EntityDataValue::Float { value },
        MetadataValue::Bool(value) => EntityDataValue::Boolean { value },
        MetadataValue::ArmadilloState(_)
        | MetadataValue::CopperGolemState(_)
        | MetadataValue::WeatheringCopperState(_)
        | MetadataValue::SnifferState(_) => of_state(value),
        MetadataValue::Item(ref stack) => EntityDataValue::ItemStack {
            value: wire(&ctx.components, Some(stack)),
        },
        MetadataValue::NoItem => EntityDataValue::ItemStack {
            value: wire(&ctx.components, None),
        },
        MetadataValue::Owner(uuid) => {
            EntityDataValue::OptionalLivingEntityReference { value: Some(uuid) }
        }
        MetadataValue::Pose(pose) => EntityDataValue::Pose {
            value: wire_pose(pose),
        },
        MetadataValue::OptionalText(_)
        | MetadataValue::NoText
        | MetadataValue::Text(_)
        | MetadataValue::String(_) => words(value)?,
        MetadataValue::Variant(registry, ref name) => variant(ctx, registry, name),
        MetadataValue::Villager {
            kind,
            profession,
            level,
        } => villager(kind, profession, level),
        MetadataValue::BlockState(state) => EntityDataValue::BlockState {
            value: VarInt(state),
        },
        MetadataValue::OptionalBlockState(state) => EntityDataValue::OptionalBlockState {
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
        MetadataValue::Beam(at) | MetadataValue::Hooked(at) => entity(ctx, value, at),
        MetadataValue::Tongue(at) => EntityDataValue::OptionalUnsignedInt {
            value: VarInt(hooked_id(ctx, at)),
        },
        MetadataValue::OptionalNumber(number) => optional(number.and_then(|n| n.try_into().ok())),
        MetadataValue::AttachedTo(uuid) => optional(ctx.roster.get(uuid).map(|m| m.entity_id)),
        MetadataValue::Direction(face) => EntityDataValue::Direction {
            value: direction(face),
        },
        MetadataValue::Dye(color) => dye(color),
        MetadataValue::Tint(color) => tint(color),
        MetadataValue::DragonBreath => EntityDataValue::Particle {
            value: crate::protocol::generated::types::Particle::DragonBreath { power: 1.0 },
        },
        MetadataValue::EffectParticles { shown, faint } => EntityDataValue::Particles {
            value: super::status_effects::particles(shown, faint),
        },
        MetadataValue::Profile(ref nbt) => EntityDataValue::ResolvableProfile {
            value: ctx.components.profile(nbt),
        },
        MetadataValue::RightHanded(right) => arm(right),
        MetadataValue::Painting(ref name) => EntityDataValue::PaintingVariant {
            value: IdOr::Id(ctx.sync.entry("painting_variant", name)),
        },
    })
}

/// The coloured particles of an area effect cloud.
fn tint(color: u32) -> EntityDataValue {
    EntityDataValue::Particle {
        value: crate::protocol::generated::types::Particle::EntityEffect {
            color: color.cast_signed(),
        },
    }
}

/// 0 is none, else the number, such as an entity ID, plus 1.
fn optional(number: Option<i32>) -> EntityDataValue {
    EntityDataValue::OptionalUnsignedInt {
        value: VarInt(number.map_or(0, |n| n.saturating_add(1))),
    }
}

/// The entity that a beam or a head reaches or a bobber hangs on. A beam and a head take its
/// ID itself, a bobber the ID plus 1, and all 0 for none.
fn entity(ctx: &EdgeContext, value: &MetadataValue, at: Option<Hooked>) -> EntityDataValue {
    let plus_one = hooked_id(ctx, at);
    let id = match value {
        MetadataValue::Beam(_) => plus_one.saturating_sub(1).max(0),
        _ => plus_one,
    };
    EntityDataValue::Int { value: VarInt(id) }
}

/// 0 is nothing, else the entity ID plus 1.
fn hooked_id(ctx: &EdgeContext, hooked: Option<Hooked>) -> i32 {
    match hooked {
        None => 0,
        Some(Hooked::Object(id)) => object_id(id) + 1,
        Some(Hooked::Player(uuid)) => ctx.roster.get(uuid).map_or(0, |m| m.entity_id + 1),
    }
}
