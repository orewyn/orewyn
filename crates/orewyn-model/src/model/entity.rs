//! An entity as clients are told of it, neutral of any protocol.

mod stored;
mod unset;

pub use stored::stored_flag;

use std::sync::Arc;

use uuid::Uuid;

use crate::model::item::ItemStack;
use crate::model::{EntityLook, Hooked, Text};

/// An angle in degrees as the protocol's byte.
#[allow(
    clippy::cast_possible_truncation,
    reason = "Java floors to an int and keeps the low byte"
)]
#[must_use]
pub fn pack_degrees(degrees: f32) -> u8 {
    ((degrees * 256.0 / 360.0).floor() as i32).to_le_bytes()[0]
}

/// A pose of an entity, as far as Orewyn sets one.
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
    /// Spinning with a Riptide trident.
    SpinAttack,
    /// A goat or frog about to jump.
    LongJumping,
    /// Falling over dead.
    Dying,
    /// A croaking frog.
    Croaking,
    /// A frog catching with its tongue.
    UsingTongue,
    /// Sitting, as a camel does.
    Sitting,
    /// A roaring warden or ravager.
    Roaring,
    /// A sniffing warden or sniffer.
    Sniffing,
    /// A warden coming out of the ground.
    Emerging,
    /// Digging into the ground.
    Digging,
    /// A breeze sliding.
    Sliding,
    /// A breeze shooting.
    Shooting,
    /// A breeze inhaling.
    Inhaling,
}

/// One value of an entity's synchronised data.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum MetadataValue {
    /// A byte, such as a set of flags.
    Byte(i8),
    /// A whole number.
    Int(i32),
    /// A long whole number, such as a time of the game.
    Long(i64),
    /// A number.
    Float(f32),
    /// A yes or no.
    Bool(bool),
    /// The number of the state of an armadillo, from 0 (open) to 3 (unrolling).
    ArmadilloState(u8),
    /// The number of what a copper golem does, from 0 (idle) to 4 (drops no item).
    CopperGolemState(u8),
    /// The number of the stage of weathered copper, from 0 (unaffected) to 3 (oxidized).
    WeatheringCopperState(u8),
    /// A pose.
    Pose(Pose),
    /// The stack of an item, on the ground or in a display.
    Item(ItemStack),
    /// No item, where one was.
    NoItem,
    /// The words of a text display.
    Text(Text),
    /// A block state ID, of a block display.
    BlockState(i32),
    /// Who an entity belongs to, such as the owner of a tamed animal.
    Owner(Uuid),
    /// A name that an entity may lack, such as its custom name.
    OptionalText(Text),
    /// No text, where one was.
    NoText,
    /// An entry of a synchronised registry by name, such as a cow's variant.
    Variant(VariantRegistry, Arc<str>),
    /// A villager's type, profession and level, by their numbers.
    Villager {
        /// The number in `minecraft:villager_type`.
        kind: u8,
        /// The number in `minecraft:villager_profession`.
        profession: u8,
        /// From 1 (novice) to 5 (master).
        level: u8,
    },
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
    /// A dye colour by its number, such as that of a cushion.
    Dye(u8),
    /// The player that a firework rocket pushes, by UUID.
    AttachedTo(Uuid),
    /// A number or none, such as the variant of a parrot on a shoulder.
    OptionalNumber(Option<u32>),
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
    /// The number of what a sniffer does, from 0 (idling) to 6 (rising).
    SnifferState(u8),
}

/// The registry of a [`MetadataValue::Variant`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum VariantRegistry {
    /// `minecraft:cat_variant`.
    Cat,
    /// `minecraft:chicken_variant`.
    Chicken,
    /// `minecraft:cow_variant`.
    Cow,
    /// `minecraft:frog_variant`.
    Frog,
    /// `minecraft:pig_variant`.
    Pig,
    /// `minecraft:wolf_variant`.
    Wolf,
    /// `minecraft:zombie_nautilus_variant`.
    ZombieNautilus,
}

impl VariantRegistry {
    /// Its registry, without `minecraft:`.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Cat => "cat_variant",
            Self::Chicken => "chicken_variant",
            Self::Cow => "cow_variant",
            Self::Frog => "frog_variant",
            Self::Pig => "pig_variant",
            Self::Wolf => "wolf_variant",
            Self::ZombieNautilus => "zombie_nautilus_variant",
        }
    }
}

/// The index of a value in the data of its entity type, and the value.
pub type Metadata = (u8, MetadataValue);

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
