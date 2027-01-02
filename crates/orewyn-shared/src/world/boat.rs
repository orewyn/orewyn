//! A boat or raft as chunk data holds it.

use crate::world::SavedEntity;
use crate::world::prelude::*;
use crate::world::{Rotation, SavedLeash, Vec3};

/// Every boat and raft of the game, by entity type, which is also the item that places it.
pub const BOATS: [&str; 22] = [
    "minecraft:acacia_boat",
    "minecraft:acacia_chest_boat",
    "minecraft:bamboo_chest_raft",
    "minecraft:bamboo_raft",
    "minecraft:birch_boat",
    "minecraft:birch_chest_boat",
    "minecraft:cherry_boat",
    "minecraft:cherry_chest_boat",
    "minecraft:dark_oak_boat",
    "minecraft:dark_oak_chest_boat",
    "minecraft:jungle_boat",
    "minecraft:jungle_chest_boat",
    "minecraft:mangrove_boat",
    "minecraft:mangrove_chest_boat",
    "minecraft:oak_boat",
    "minecraft:oak_chest_boat",
    "minecraft:pale_oak_boat",
    "minecraft:pale_oak_chest_boat",
    "minecraft:poplar_boat",
    "minecraft:poplar_chest_boat",
    "minecraft:spruce_boat",
    "minecraft:spruce_chest_boat",
];

/// What a boat is: one of [`BOATS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoatKind(&'static str);

impl BoatKind {
    /// The kind of the entity type or item `id`, if it is a boat or raft.
    #[must_use]
    pub fn of(id: &str) -> Option<Self> {
        BOATS.iter().find(|&&b| b == id).map(|&b| Self(b))
    }

    /// The entity type, which is also the item that places it.
    #[must_use]
    pub const fn id(self) -> &'static str {
        self.0
    }

    /// Whether it carries a chest, which leaves one seat.
    #[must_use]
    pub fn has_chest(self) -> bool {
        self.0.contains("_chest_")
    }

    /// Whether it is a raft, whose riders sit higher.
    #[must_use]
    pub fn is_raft(self) -> bool {
        self.0.ends_with("_raft")
    }

    /// The number of passengers that can sit in it.
    #[must_use]
    pub fn seats(self) -> usize {
        if self.has_chest() { 1 } else { 2 }
    }
}

/// A boat that was in a chunk when the chunk was saved.
#[derive(Debug, Clone)]
pub struct SavedBoat {
    /// What it is.
    pub kind: BoatKind,
    /// The middle of its lower face.
    pub position: Vec3,
    /// Blocks per tick.
    pub motion: Vec3,
    /// Yaw and pitch in degrees.
    pub rotation: Rotation,
    /// Every other field of the entity as network NBT, written back as it was. It is empty for a
    /// boat that the running world made. A chest boat keeps its items here.
    pub nbt: Vec<u8>,
    /// What holds its leash.
    pub leash: Option<SavedLeash>,
    /// Who sits in it, as vanilla's `Passengers`, in seat order.
    pub riders: Vec<SavedEntity>,
}

/// By the bits of the numbers, so that a chunk stays `Eq`.
impl PartialEq for SavedBoat {
    fn eq(&self, other: &Self) -> bool {
        let turn = |r: Rotation| <[f32; 2]>::from(r).map(f32::to_bits);
        let bits = |v: Vec3| <[f64; 3]>::from(v).map(f64::to_bits);
        (self.kind, &self.nbt, self.leash) == (other.kind, &other.nbt, other.leash)
            && self.riders == other.riders
            && turn(self.rotation) == turn(other.rotation)
            && bits(self.position) == bits(other.position)
            && bits(self.motion) == bits(other.motion)
    }
}

impl Eq for SavedBoat {}
