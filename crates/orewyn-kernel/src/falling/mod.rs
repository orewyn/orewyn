//! Blocks in the air: the falling blocks and the primed TNT of each world, their flight,
//! landing and end ([ADR-0229](../../../../docs/adr/ADR-0229-falling-blocks.md),
//! [ADR-0271](../../../../docs/adr/ADR-0271-explosions.md)). What falls and what it lands on is
//! the block provider's to say.
//!
//! Water and lava currents carry primed TNT and no falling block, as in vanilla.
//!
//! `ponytail:` a falling block moves only down. Upgrade path: the entity framework of 0.3.0.

mod ended;
mod saved;
mod step;
mod tnt;
mod weigh;

pub(crate) use step::SIZE as FALL_SIZE;
pub(crate) use tnt::FUSE;

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::{ChunkPos, SavedFall};
use uuid::Uuid;

use crate::kernel::entities::Gravity;
use crate::kernel::store::EntityId;
use crate::kernel::vehicle::{block_of, chunk_at};

/// One block in the air.
#[derive(Debug)]
pub(crate) struct Faller {
    pub state: u32,
    pub position: [f64; 3],
    /// Blocks per tick. A falling block moves sideways only when an explosion pushed it.
    pub velocity: [f64; 3],
    /// Ticks until primed TNT explodes; `None` for a falling block.
    pub fuse: Option<u16>,
    /// The player who lit it, whom its explosion's damage is of.
    pub owner: Option<EntityId>,
    pub gravity: Gravity,
    time: u32,
    /// How many blocks a falling stalactite's tip fell with, itself included; 0 otherwise and
    /// after a load.
    column: u32,
    /// How far it has fallen since it was last held.
    distance: f64,
    /// What the block that it is in keeps of its speed.
    slowed: Option<f64>,
    /// What the saved entity had that the kernel does not read.
    pub(crate) nbt: Vec<u8>,
}

impl Faller {
    pub(crate) fn saved(&self) -> SavedFall {
        SavedFall {
            state: self.state,
            position: self.position.into(),
            motion: self.velocity.into(),
            fuse: self.fuse,
            time: self.time,
            nbt: self.nbt.clone(),
        }
    }
}

/// The falling blocks of one world.
#[derive(Debug, Default)]
pub(crate) struct Fallers {
    /// By number, which is the order in which they started.
    all: BTreeMap<u64, Faller>,
    /// The numbers by chunk. A chunk stays here when its last block has landed, so that its
    /// next save says so.
    chunks: BTreeMap<ChunkPos, BTreeSet<u64>>,
    next: u64,
    /// The heavy blocks that landed since the last look.
    pub(crate) struck: Vec<Struck>,
    /// The blocks that ended as items since the last look: where, and their state.
    pub(crate) dropped: Vec<([f64; 3], u32)>,
    /// The blocks with data of their own that landed since the last look: where, their
    /// state, and the NBT of the entity that they were.
    pub(crate) placed: Vec<(Pos, u32, Vec<u8>)>,
}

/// A heavy block that landed: where, and what it does to who is there.
#[derive(Debug)]
pub(crate) struct Struck {
    pub at: Aabb,
    /// The damage type.
    pub kind: &'static str,
    pub damage: f32,
}

impl Fallers {
    /// Moves the block `id`, which was in the chunk `from`, to the index of where it is now.
    /// Returns that chunk if it is another, which then has a change to save.
    fn moved(&mut self, id: u64, from: ChunkPos) -> Option<ChunkPos> {
        let to = chunk_at(self.all.get(&id)?.position);
        if to == from {
            return None;
        }
        if let Some(ids) = self.chunks.get_mut(&from) {
            ids.remove(&id);
        }
        self.chunks.entry(to).or_default().insert(id);
        Some(to)
    }

    /// Lets `push` change the velocity of each block in the air, given its position and
    /// whether it is TNT.
    pub(crate) fn push(&mut self, mut push: impl FnMut([f64; 3], bool) -> Option<[f64; 3]>) {
        for f in self.all.values_mut() {
            if let Some(by) = push(f.position, f.fuse.is_some()) {
                f.velocity = std::array::from_fn(|a| f.velocity[a] + by[a]);
            }
        }
    }

    /// Adds `way` to the speed of the block `id`. Returns its chunk, which has a change to
    /// save.
    pub(crate) fn shove(&mut self, id: u64, way: [f64; 3]) -> Option<ChunkPos> {
        let f = self.all.get_mut(&id)?;
        f.velocity = std::array::from_fn(|a| f.velocity[a] + way[a]);
        Some(chunk_at(f.position))
    }

    fn add(&mut self, faller: Faller) {
        let id = self.next;
        self.next += 1;
        self.chunks
            .entry(chunk_at(faller.position))
            .or_default()
            .insert(id);
        self.all.insert(id, faller);
    }

    fn remove(&mut self, id: u64) {
        if let Some(f) = self.all.remove(&id)
            && let Some(ids) = self.chunks.get_mut(&chunk_at(f.position))
        {
            ids.remove(&id);
        }
    }

    /// Takes away the blocks in the air that meet `area`. Returns their chunks, which have a
    /// change to save.
    pub(crate) fn discard(&mut self, area: &Aabb) -> Vec<ChunkPos> {
        let body = |f: &Faller| Aabb::of_entity(f.position.into(), 0.98, 0.98);
        let mut touched = Vec::new();
        let chunks = &mut self.chunks;
        self.all.retain(|id, f| {
            let gone = body(f).intersects(area);
            if gone {
                let chunk = chunk_at(f.position);
                if let Some(ids) = chunks.get_mut(&chunk) {
                    ids.remove(id);
                }
                touched.push(chunk);
            }
            !gone
        });
        touched
    }

    /// How many blocks are falling.
    pub(crate) fn len(&self) -> usize {
        self.all.len()
    }

    /// The number of the block in the air that clients know by `uuid`.
    pub(crate) fn find(&self, world: &str, uuid: Uuid) -> Option<u64> {
        self.all
            .keys()
            .copied()
            .find(|&id| Self::uuid(world, id) == uuid)
    }

    pub(crate) fn get(&self, id: u64) -> Option<&Faller> {
        self.all.get(&id)
    }

    /// Puts `new` onto the block `id`. Returns its chunks before and after, which have a
    /// change to save.
    pub(crate) fn load(&mut self, id: u64, new: &SavedFall) -> Option<[ChunkPos; 2]> {
        let f = self.all.get_mut(&id)?;
        let from = chunk_at(f.position);
        f.state = new.state;
        f.position = new.position.into();
        f.velocity = new.motion.into();
        f.fuse = new.fuse;
        f.time = new.time;
        f.gravity = Gravity::stored(&new.nbt);
        f.nbt.clone_from(&new.nbt);
        let to = self.moved(id, from).unwrap_or(from);
        Some([from, to])
    }

    /// Every falling block with its number.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (u64, &Faller)> {
        self.all.iter().map(|(&id, f)| (id, f))
    }

    /// The identity that clients know a falling block of `world` by.
    pub(crate) fn uuid(world: &str, id: u64) -> Uuid {
        let hash = crate::model::hash_bytes(world.as_bytes());
        let mut bytes = Uuid::from_u64_pair(hash, id).into_bytes();
        bytes[6] = 0x30 | (bytes[6] & 0x0f);
        bytes[8] = 0x80 | (bytes[8] & 0x3f);
        Uuid::from_bytes(bytes)
    }
}
