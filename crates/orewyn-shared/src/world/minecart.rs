//! A minecart as chunk data holds it.

use crate::world::SavedEntity;
use crate::world::prelude::*;
use crate::world::{Rotation, Vec3};

/// What a minecart is, with what its kind keeps beside its items.
#[derive(Debug, Clone, Copy, Default)]
pub enum CartKind {
    /// The plain minecart, which only rides.
    #[default]
    Plain,
    /// Holds 27 slots.
    Chest,
    /// Keeps a command, which a plugin runs.
    Command,
    /// Keeps the data of a monster spawner, which a plugin runs.
    Spawner,
    /// Holds 5 slots and fills them as a hopper does, while it is enabled.
    Hopper {
        /// No powered activator rail has stopped it.
        enabled: bool,
    },
    /// Drives itself while it has fuel.
    Furnace {
        /// The ticks that the fuel lasts.
        fuel: i16,
        /// Where it drives. As in vanilla it takes up the fall of the cart as y, which no
        /// save keeps.
        push: Vec3,
    },
    /// Explodes when its fuse runs out, when it lands hard or when it runs into something.
    Tnt {
        /// The ticks until it explodes. The value is -1 while nothing has lit it.
        fuse: i16,
        /// The radius of the explosion of a cart at rest.
        power: f32,
        /// How much of the speed adds to the radius.
        speed: f32,
        /// How far it has fallen since it last stood.
        fall: f64,
    },
}

impl CartKind {
    /// The entity type of the kind, which for every kind but the spawner cart is also the
    /// item that places it.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Plain => "minecraft:minecart",
            Self::Chest => "minecraft:chest_minecart",
            Self::Command => "minecraft:command_block_minecart",
            Self::Spawner => "minecraft:spawner_minecart",
            Self::Hopper { .. } => "minecraft:hopper_minecart",
            Self::Furnace { .. } => "minecraft:furnace_minecart",
            Self::Tnt { .. } => "minecraft:tnt_minecart",
        }
    }

    /// A new cart of the type `id`, if the running world has its kind.
    #[must_use]
    pub fn of(id: &str) -> Option<Self> {
        let new = [
            Self::Plain,
            Self::Chest,
            Self::Command,
            Self::Spawner,
            Self::Hopper { enabled: true },
            Self::Furnace {
                fuel: 0,
                push: Vec3::new(0.0, 0.0, 0.0),
            },
            Self::Tnt {
                fuse: -1,
                power: 4.0,
                speed: 1.0,
                fall: 0.0,
            },
        ];
        new.into_iter().find(|kind| kind.id() == id)
    }

    /// The fields by their bits, so that a chunk stays `Eq`.
    #[must_use]
    pub fn bits(self) -> (&'static str, bool, i16, [u64; 3]) {
        // The second number is the fuel or the fuse, and the last three the push, or the
        // fall, power and speed factor.
        let (enabled, ticks, numbers) = match self {
            Self::Plain | Self::Chest | Self::Command | Self::Spawner => (false, 0, [0.0; 3]),
            Self::Hopper { enabled } => (enabled, 0, [0.0; 3]),
            Self::Furnace { fuel, push } => (false, fuel, push.into()),
            Self::Tnt {
                fuse,
                power,
                speed,
                fall,
            } => (false, fuse, [fall, f64::from(power), f64::from(speed)]),
        };
        (self.id(), enabled, ticks, numbers.map(f64::to_bits))
    }
}

impl PartialEq for CartKind {
    fn eq(&self, other: &Self) -> bool {
        self.bits() == other.bits()
    }
}

impl Eq for CartKind {}

/// A minecart that was in a chunk when the chunk was saved.
#[derive(Debug, Clone, Default)]
pub struct SavedCart {
    /// What it is.
    pub kind: CartKind,
    /// The middle of its lower face.
    pub position: Vec3,
    /// Blocks per tick.
    pub motion: Vec3,
    /// Yaw and pitch in degrees.
    pub rotation: Rotation,
    /// Whether it rides backwards, which turns its yaw around.
    pub flipped: bool,
    /// Every other field of the entity as network NBT, written back as it was. It is empty for a
    /// cart that the running world made.
    pub nbt: Vec<u8>,
    /// Who sits in it, as vanilla's `Passengers`, in seat order.
    pub riders: Vec<SavedEntity>,
}

/// By the bits of the numbers, so that a chunk stays `Eq`.
impl PartialEq for SavedCart {
    fn eq(&self, other: &Self) -> bool {
        let turn = |r: Rotation| <[f32; 2]>::from(r).map(f32::to_bits);
        let bits = |v: Vec3| <[f64; 3]>::from(v).map(f64::to_bits);
        (self.flipped, self.kind, &self.nbt) == (other.flipped, other.kind, &other.nbt)
            && self.riders == other.riders
            && turn(self.rotation) == turn(other.rotation)
            && bits(self.position) == bits(other.position)
            && bits(self.motion) == bits(other.motion)
    }
}

impl Eq for SavedCart {}
