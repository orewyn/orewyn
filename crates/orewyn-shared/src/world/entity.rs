//! An entity of the kernel as chunk data holds it
//! ([ADR i1036](../../../../docs/adr/i1036-entities-are-saved-with-their-chunk.md)): mobs, loose
//! items and orbs, and what plugins and commands spawned. The falling blocks, minecarts and
//! placed entities have their own lists.

use crate::world::mobs::{Life, Tame};
use crate::world::prelude::{Box, String, Vec};
use crate::world::spawning::Category;

/// One entity, with those that ride it.
#[derive(Debug, Clone, Default)]
pub struct SavedEntity {
    /// Its type, without `minecraft:`.
    pub kind: String,
    /// Its UUID.
    pub uuid: [u8; 16],
    /// Where it is.
    pub position: [f64; 3],
    /// Blocks per tick.
    pub motion: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// Whether it stands on a block.
    pub on_ground: bool,
    /// Whether it never despawns, as vanilla's `PersistenceRequired`.
    pub persistent: bool,
    /// The fence block whose knot holds its leash, as vanilla's `leash`.
    pub leash: Option<[i32; 3]>,
    /// The age and love of an animal, as vanilla's `Age` and `InLove`.
    pub life: Life,
    /// Who tamed it, as vanilla's `Owner` and `Sitting`.
    pub tame: Option<Tame>,
    /// The health of a mob that was hurt, as vanilla's `Health`.
    pub health: Option<f32>,
    /// What a dropped item or an experience orb holds.
    pub loose: Option<SavedLoose>,
    /// What only orewyn keeps; `None` for an entity that another program wrote.
    pub state: Option<Box<SavedState>>,
    /// The entities that ride it, in seat order.
    pub passengers: Vec<SavedEntity>,
    /// The whole entity as network NBT, so that what orewyn does not type is written back;
    /// empty for one that the running world made.
    pub nbt: Vec<u8>,
}

/// What a dropped item or an experience orb keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedLoose {
    /// The stack of an item as network NBT; empty for an orb.
    pub item: Vec<u8>,
    /// The experience of an orb.
    pub value: u32,
    /// Ticks that it has been simulated.
    pub age: u32,
    /// Ticks until a player can pick it up.
    pub delay: u32,
}

/// The part of an entity that vanilla has no field for.
#[derive(Debug, Clone, Default)]
pub struct SavedState {
    /// The extra number of its spawn packet.
    pub data: i32,
    /// The outside spawned or steers it, so it has no mind of its own.
    pub steered: bool,
    /// Its synchronised data, as the kernel encodes it; empty for none.
    pub synced: Vec<u8>,
    /// What the spawn cycle keeps of a mob that it spawned.
    pub natural: Option<SavedNatural>,
    /// The plugin that spawned it.
    pub owner: Option<SavedOwner>,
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

/// The plugin that an entity is of.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SavedOwner {
    /// The plugin ID.
    pub plugin: String,
    /// The plugin's number for the entity.
    pub number: u32,
    /// Its components: ID, schema version and row.
    pub components: Vec<(String, u32, Vec<u8>)>,
    /// What plugins store on it, as `host:data` answers it.
    pub values: Vec<u8>,
}

impl SavedEntity {
    /// What two states of an entity are compared by: its numbers by their bits.
    fn key(&self) -> ([u64; 6], [u32; 2], bool, bool) {
        let [x, y, z] = self.position.map(f64::to_bits);
        let [vx, vy, vz] = self.motion.map(f64::to_bits);
        let turn = self.rotation.map(f32::to_bits);
        ([x, y, z, vx, vy, vz], turn, self.on_ground, self.persistent)
    }
}

/// By the bits of the numbers, so that a chunk stays `Eq`.
impl PartialEq for SavedEntity {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
            && self.health.map(f32::to_bits) == other.health.map(f32::to_bits)
            && (&self.kind, self.uuid, &self.loose, self.life, self.leash)
                == (
                    &other.kind,
                    other.uuid,
                    &other.loose,
                    other.life,
                    other.leash,
                )
            && self.tame == other.tame
            && (&self.state, &self.passengers, &self.nbt)
                == (&other.state, &other.passengers, &other.nbt)
    }
}

impl Eq for SavedEntity {}

impl PartialEq for SavedState {
    fn eq(&self, other: &Self) -> bool {
        (self.data, self.steered, &self.synced) == (other.data, other.steered, &other.synced)
            && (&self.natural, &self.owner) == (&other.natural, &other.owner)
    }
}

impl Eq for SavedState {}

impl PartialEq for SavedNatural {
    fn eq(&self, other: &Self) -> bool {
        self.size.map(f64::to_bits) == other.size.map(f64::to_bits)
            && (self.category, self.age, self.idle) == (other.category, other.age, other.idle)
    }
}

impl Eq for SavedNatural {}
