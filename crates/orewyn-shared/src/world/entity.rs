//! An entity of the kernel as chunk data holds it
//! ([ADR-0448](../../../../docs/adr/ADR-0448-entities-are-saved-with-their-chunk.md)): mobs, loose
//! items and orbs, and what plugins and commands spawned. The falling blocks, minecarts and
//! placed entities have their own lists.

use super::{SavedCloud, SavedEffect, SavedShot};
use crate::world::mobs::{Life, MobAttributes, Tame};
use crate::world::prelude::{Box, String, Vec};
use crate::world::spawning::Category;
use crate::world::{BlockPos, Rotation, Vec3};

/// What holds a saved leash, as vanilla's `leash`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedLeash {
    /// The knot on the fence at this block.
    Fence(BlockPos),
    /// The mob with this UUID.
    Entity([u8; 16]),
}

/// One entity, with those that ride it.
#[derive(Debug, Clone, Default)]
pub struct SavedEntity {
    /// Its type, without `minecraft:`.
    pub kind: String,
    /// Its UUID.
    pub uuid: [u8; 16],
    /// Where it is.
    pub position: Vec3,
    /// Blocks per tick.
    pub motion: Vec3,
    /// The way it faces.
    pub rotation: Rotation,
    /// Whether it stands on a block.
    pub on_ground: bool,
    /// Whether it never despawns, as vanilla's `PersistenceRequired`.
    pub persistent: bool,
    /// What holds its leash.
    pub leash: Option<SavedLeash>,
    /// The age and love of an animal, as vanilla's `Age` and `InLove`.
    pub life: Life,
    /// Who tamed it, as vanilla's `Owner` and `Sitting`.
    pub tame: Option<Tame>,
    /// The health of a mob that was hurt, as vanilla's `Health`.
    pub health: Option<f32>,
    /// The status effects of a mob, as vanilla's `active_effects`.
    pub effects: Vec<SavedEffect>,
    /// Its yellow hearts, as vanilla's `AbsorptionAmount`.
    pub absorption: f32,
    /// What a dropped item or an experience orb holds.
    pub loose: Option<SavedLoose>,
    /// What an arrow, a trident or a thrown thing that flies or sticks keeps.
    pub shot: Option<Box<SavedShot>>,
    /// What an area effect cloud that runs keeps.
    pub cloud: Option<Box<SavedCloud>>,
    /// What only Orewyn keeps. `None` is for an entity that another program wrote.
    pub state: Option<Box<SavedState>>,
    /// Its tags, as vanilla's `Tags`.
    pub tags: Vec<String>,
    /// The entities that ride it, in seat order.
    pub passengers: Vec<SavedEntity>,
    /// The whole entity as network NBT, so that what Orewyn does not type is written back. It is
    /// empty for one that the running world made.
    pub nbt: Vec<u8>,
}

/// What a dropped item or an experience orb keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedLoose {
    /// The stack of an item as network NBT. It is empty for an orb.
    pub item: Vec<u8>,
    /// The experience of an orb.
    pub value: u32,
    /// Ticks that it has been simulated, as vanilla's `Age`.
    pub age: i32,
    /// Ticks until a player can pick it up, as vanilla's `PickupDelay`. No player picks up
    /// one with a negative delay.
    pub delay: i32,
    /// The only player who can pick up an item, as vanilla's `Owner`.
    pub owner: Option<[u8; 16]>,
}

/// The part of an entity that vanilla has no field for.
#[derive(Debug, Clone, Default)]
pub struct SavedState {
    /// The extra number of its spawn packet.
    pub data: i32,
    /// The outside spawned or steers it, so it has no mind of its own.
    pub steered: bool,
    /// Its synchronised data, as the kernel encodes it. It is empty for none.
    pub synced: Vec<u8>,
    /// What the spawn cycle keeps of a mob that it spawned.
    pub natural: Option<SavedNatural>,
    /// The plugin that spawned it.
    pub owner: Option<super::SavedOwner>,
    /// What plugins store on it, as `host:data` answers it.
    pub values: Vec<u8>,
    /// What a mob has of its own, as its provider gave it.
    pub attributes: Option<MobAttributes>,
    /// What plugins changed of its attributes, as the kernel encodes it. It is empty for
    /// none.
    pub changed: Vec<u8>,
}

/// What the spawn cycle keeps of a mob.
#[derive(Debug, Clone, Copy)]
pub struct SavedNatural {
    /// `[width, height]`.
    pub size: [f64; 2],
    /// The category of a plugin mob.
    pub category: Option<Category>,
    /// Ticks since it spawned.
    pub age: u32,
    /// Ticks since a player was last near.
    pub idle: u32,
}

impl SavedEntity {
    /// What two states of an entity are compared by: its numbers by their bits.
    fn key(&self) -> ([u64; 6], [u32; 2], bool, bool) {
        let [x, y, z] = <[f64; 3]>::from(self.position).map(f64::to_bits);
        let [vx, vy, vz] = <[f64; 3]>::from(self.motion).map(f64::to_bits);
        let turn = <[f32; 2]>::from(self.rotation).map(f32::to_bits);
        ([x, y, z, vx, vy, vz], turn, self.on_ground, self.persistent)
    }
}

/// By the bits of the numbers, so that a chunk stays `Eq`.
impl PartialEq for SavedEntity {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
            && self.health.map(f32::to_bits) == other.health.map(f32::to_bits)
            && self.absorption.to_bits() == other.absorption.to_bits()
            && self.effects == other.effects
            && (&self.kind, self.uuid, &self.loose, self.life, self.leash)
                == (
                    &other.kind,
                    other.uuid,
                    &other.loose,
                    other.life,
                    other.leash,
                )
            && self.tame == other.tame
            && self.tags == other.tags
            && (&self.shot, &self.cloud) == (&other.shot, &other.cloud)
            && (&self.state, &self.passengers, &self.nbt)
                == (&other.state, &other.passengers, &other.nbt)
    }
}

impl Eq for SavedEntity {}

impl PartialEq for SavedState {
    fn eq(&self, other: &Self) -> bool {
        (self.data, self.steered, &self.synced, &self.values)
            == (other.data, other.steered, &other.synced, &other.values)
            && self.changed == other.changed
            && (&self.natural, &self.owner) == (&other.natural, &other.owner)
            && self.attributes.map(bits) == other.attributes.map(bits)
    }
}

impl Eq for SavedState {}

fn bits(a: MobAttributes) -> (u64, u64, u32) {
    (a.speed.to_bits(), a.jump.to_bits(), a.health.to_bits())
}

impl PartialEq for SavedNatural {
    fn eq(&self, other: &Self) -> bool {
        self.size.map(f64::to_bits) == other.size.map(f64::to_bits)
            && (self.category, self.age, self.idle) == (other.category, other.age, other.idle)
    }
}

impl Eq for SavedNatural {}
