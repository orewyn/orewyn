//! An entity as clients are told of it, neutral of any protocol.

use std::sync::Arc;

use uuid::Uuid;

use crate::model::Text;
use crate::model::item::ItemStack;
use crate::model::npc::NpcLook;
use crate::model::tracking::Stance;

/// An angle in degrees as the protocol's byte, vanilla's `Mth.packDegrees`.
#[allow(
    clippy::cast_possible_truncation,
    reason = "Java floors to an int and keeps the low byte"
)]
#[must_use]
pub fn pack_degrees(degrees: f32) -> u8 {
    ((degrees * 256.0 / 360.0).floor() as i32).to_le_bytes()[0]
}

/// A pose of an entity, as far as orewyn sets one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Pose {
    /// Upright.
    #[default]
    Standing,
    /// Gliding with an elytra.
    FallFlying,
    /// Swimming.
    Swimming,
    /// Sneaking.
    Crouching,
    /// Lying in a bed.
    Sleeping,
}

/// One value of an entity's synchronised data.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum MetadataValue {
    /// A byte, such as a set of flags.
    Byte(i8),
    /// A whole number.
    Int(i32),
    /// A number.
    Float(f32),
    /// A yes or no.
    Bool(bool),
    /// A pose.
    Pose(Pose),
    /// The stack of an item, on the ground or in a display.
    Item(ItemStack),
    /// The words of a text display.
    Text(Text),
    /// A block state ID, of a block display.
    BlockState(i32),
    /// Three numbers, such as the scale of a display.
    Vector([f32; 3]),
    /// A rotation as a quaternion `[x, y, z, w]`.
    Quaternion([f32; 4]),
    /// Three angles in degrees, such as the pose of a limb.
    Rotations([f32; 3]),
    /// A block position or none, such as where a sleeper's bed is.
    OptionalPos(Option<[i32; 3]>),
    /// A side of a block, 0 (down) to 5 (east).
    Direction(u8),
    /// A painting variant by name.
    Painting(Arc<str>),
    /// The player that a firework rocket pushes, by UUID.
    AttachedTo(Uuid),
    /// The coloured particles of an area effect cloud, as `0xAARRGGBB`.
    Tint(u32),
    /// The particles of status effects, as [`crate::model::Effect::bit`]s.
    EffectParticles {
        /// The effects that show.
        shown: u64,
        /// Those of them that are ambient.
        faint: u64,
    },
    /// The entity that a fishing bobber hangs on, or none.
    Hooked(Option<Hooked>),
}

/// An entity by what a client's ID for it comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Hooked {
    /// Anything that is no player, by kernel ID.
    Object(u64),
    /// A player.
    Player(Uuid),
}

/// The index of a value in the data of its entity type, and the value.
pub type Metadata = (u8, MetadataValue);

/// What an entity is.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum EntityLook {
    /// A player; the edge knows its profile.
    Player(Stance),
    /// An NPC.
    Npc(Arc<NpcLook>, Stance),
    /// Anything else, by its ID in `minecraft:entity_type`.
    Object {
        /// The type.
        kind: u16,
        /// The type's extra number of a spawn, such as the block state of a falling block.
        data: i32,
        /// The values that differ from the type's defaults.
        metadata: Vec<Metadata>,
    },
    /// An object whose spawn names the player that it belongs to, such as a fishing bobber.
    Owned {
        /// The type.
        kind: u16,
        /// The player.
        owner: Uuid,
        /// The values that differ from the type's defaults.
        metadata: Vec<Metadata>,
    },
}

/// An entity that came into view.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EntitySpawn {
    /// Its stable kernel ID.
    pub id: u64,
    /// Its UUID.
    pub uuid: Uuid,
    /// What it is.
    pub look: EntityLook,
    /// Where it is.
    pub position: [f64; 3],
    /// Packed yaw.
    pub yaw: u8,
    /// Packed pitch.
    pub pitch: u8,
    /// Packed head yaw.
    pub head_yaw: u8,
    /// Blocks per tick.
    pub velocity: [f64; 3],
}

/// How an entity moved: one packet in vanilla's protocol.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Moved {
    /// The full state (`entity_position_sync`).
    Sync {
        /// Position.
        position: [f64; 3],
        /// Velocity.
        velocity: [f64; 3],
        /// Yaw in degrees.
        yaw: f32,
        /// Pitch in degrees.
        pitch: f32,
        /// Whether it stands on the ground.
        on_ground: bool,
    },
    /// A move from the last position, in 1/4096 of a block.
    Delta {
        /// The move along x, y and z.
        delta: [i16; 3],
        /// Packed yaw and pitch, when they are sent too.
        rotation: Option<[u8; 2]>,
        /// Whether it stands on the ground.
        on_ground: bool,
    },
    /// Rotation only.
    Rotate {
        /// Packed yaw and pitch.
        rotation: [u8; 2],
        /// Whether it stands on the ground.
        on_ground: bool,
    },
}

/// What changed about one entity in one tick.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EntityUpdate {
    /// The entity.
    pub id: u64,
    /// A change of velocity; it goes before the movement.
    pub velocity: Option<[f64; 3]>,
    /// The movement.
    pub movement: Option<Moved>,
    /// A new packed head yaw.
    pub head_yaw: Option<u8>,
    /// The values that changed.
    pub metadata: Vec<Metadata>,
}
