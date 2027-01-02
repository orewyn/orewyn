//! The vehicles of one kind in one world, by number and by chunk.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::{Chunk, ChunkPos};
use uuid::Uuid;

/// A vehicle that a chunk saves.
pub(crate) trait Vehicle: Sized {
    /// The vehicle as chunk data holds it.
    type Saved;
    /// What the family is called, which keeps the identities of two families apart.
    const FAMILY: &'static str;
    /// The width and height of its box.
    const SIZE: [f64; 2];

    fn position(&self) -> [f64; 3];
    fn crew(&mut self) -> &mut super::Crew;
    /// Whether a player file keeps it instead of its chunk.
    fn carried(&self) -> bool;
    /// The stored NBT that the running world keeps for it.
    fn nbt(&self) -> &[u8];
    fn nbt_mut(&mut self) -> &mut Vec<u8>;
    fn saved(&self) -> Self::Saved;
    fn restored(saved: &Self::Saved) -> Self;
    fn saved_position(saved: &Self::Saved) -> [f64; 3];
    /// Where chunk data keeps the family.
    fn list(chunk: &mut Chunk) -> &mut Option<Vec<Self::Saved>>;
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
pub(crate) fn block_of([x, y, z]: [f64; 3]) -> Pos {
    [x.floor() as i32, y.floor() as i32, z.floor() as i32]
}

pub(crate) fn chunk_at(position: [f64; 3]) -> ChunkPos {
    let [x, _, z] = block_of(position);
    ChunkPos::of_block(x, z)
}

/// The vehicles of one family in one world.
#[derive(Debug)]
pub(crate) struct Fleet<V> {
    /// By number, which is the order in which they appeared.
    pub(crate) all: BTreeMap<u64, V>,
    /// The numbers by chunk. A chunk stays here when its last vehicle has left, so that its
    /// next save says so.
    pub(crate) chunks: BTreeMap<ChunkPos, BTreeSet<u64>>,
    /// Those that sit on something, which do not move by themselves.
    pub(crate) held: BTreeSet<u64>,
    next: u64,
}

impl<V> Default for Fleet<V> {
    fn default() -> Self {
        Self {
            all: BTreeMap::new(),
            chunks: BTreeMap::new(),
            held: BTreeSet::new(),
            next: 0,
        }
    }
}

impl<V: Vehicle> Fleet<V> {
    /// Whether the world has none of the family.
    pub(crate) fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// Adds a vehicle and returns its number.
    pub(crate) fn add(&mut self, vehicle: V) -> u64 {
        let id = self.next;
        self.next += 1;
        self.put(id, vehicle);
        id
    }

    /// Puts a vehicle under its number, in the chunk where it is.
    pub(crate) fn put(&mut self, id: u64, vehicle: V) {
        self.chunks
            .entry(chunk_at(vehicle.position()))
            .or_default()
            .insert(id);
        self.all.insert(id, vehicle);
    }

    /// Takes a vehicle out.
    pub(crate) fn take(&mut self, id: u64) -> Option<V> {
        let vehicle = self.all.remove(&id)?;
        if let Some(ids) = self.chunks.get_mut(&chunk_at(vehicle.position())) {
            ids.remove(&id);
        }
        Some(vehicle)
    }

    pub(crate) fn get(&self, id: u64) -> Option<&V> {
        self.all.get(&id)
    }

    pub(crate) fn get_mut(&mut self, id: u64) -> Option<&mut V> {
        self.all.get_mut(&id)
    }

    /// Every vehicle with its number.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (u64, &V)> {
        self.all.iter().map(|(&id, v)| (id, v))
    }

    /// The identity that clients know a vehicle of `world` by.
    pub(crate) fn uuid(world: &str, id: u64) -> Uuid {
        let hash = crate::model::hash_bytes(format!("{}:{world}", V::FAMILY).as_bytes());
        let mut bytes = Uuid::from_u64_pair(hash, id).into_bytes();
        bytes[6] = 0x30 | (bytes[6] & 0x0f);
        bytes[8] = 0x80 | (bytes[8] & 0x3f);
        Uuid::from_bytes(bytes)
    }

    /// The number of the vehicle of `world` whose identity is `uuid`.
    pub(crate) fn find(&self, world: &str, uuid: Uuid) -> Option<u64> {
        let mut numbers = self.all.keys().copied();
        numbers.find(|&id| Self::uuid(world, id) == uuid)
    }

    /// Takes up the vehicles of a chunk that reached `full`. Once a chunk is tracked, the
    /// vehicles here are the truth and what its data holds is old.
    pub(crate) fn open(&mut self, pos: ChunkPos, saved: &[V::Saved]) {
        if self.tracks(pos) {
            return;
        }
        self.chunks.entry(pos).or_default();
        for one in saved {
            // One filed under the wrong chunk would hide those of the chunk it is in.
            if chunk_at(V::saved_position(one)) != pos {
                tracing::warn!(
                    "a {} of chunk {pos:?} lies outside it and is dropped",
                    V::FAMILY
                );
                continue;
            }
            self.add_saved(one);
        }
    }

    /// Adds a vehicle as chunk data holds it.
    pub(crate) fn add_saved(&mut self, saved: &V::Saved) -> u64 {
        self.add(V::restored(saved))
    }

    /// Every vehicle as chunk data holds it.
    pub(crate) fn all_saved(&self) -> impl Iterator<Item = V::Saved> {
        self.all.values().map(V::saved)
    }

    /// Takes away the vehicles whose box meets `area`, with what they hold. Returns their
    /// chunks, which have a change to save.
    pub(crate) fn discard(&mut self, area: &Aabb) -> Vec<ChunkPos> {
        let [width, height] = V::SIZE;
        let body = |v: &V| Aabb::of_entity(v.position().into(), width, height);
        self.take_where(|v| body(v).intersects(area))
    }

    /// The same for the vehicles that `gone` says so of.
    pub(crate) fn take_where(&mut self, gone: impl Fn(&V) -> bool) -> Vec<ChunkPos> {
        let met = self.all.iter().filter(|(_, v)| gone(v));
        let gone: Vec<u64> = met.map(|(&id, _)| id).collect();
        gone.iter()
            .filter_map(|&id| Some(chunk_at(self.take(id)?.position())))
            .collect()
    }

    /// Forgets every vehicle, for a world that goes back to its template. The numbers go on,
    /// so that no new one takes the identity of an old one.
    pub(crate) fn clear(&mut self) {
        self.all.clear();
        self.chunks.clear();
    }

    /// The vehicles of the chunk at `pos` and of those around it.
    pub(crate) fn around(&self, pos: ChunkPos) -> impl Iterator<Item = u64> {
        (-1..=1)
            .flat_map(move |dx| {
                (-1..=1).map(move |dz| ChunkPos {
                    x: pos.x.saturating_add(dx),
                    z: pos.z.saturating_add(dz),
                })
            })
            .filter_map(|p| self.chunks.get(&p))
            .flatten()
            .copied()
    }

    /// Whether a chunk has or had a vehicle since it loaded.
    pub(crate) fn tracks(&self, pos: ChunkPos) -> bool {
        self.chunks.contains_key(&pos)
    }

    /// Writes the vehicles of a chunk into the copy that is saved.
    pub(crate) fn save(&self, pos: ChunkPos, chunk: &mut Chunk) {
        if let Some(saved) = self.saved(pos) {
            *V::list(chunk) = Some(saved);
        }
    }

    /// The vehicles of a chunk as chunk data holds them; `None` leaves the chunk's.
    pub(crate) fn saved(&self, pos: ChunkPos) -> Option<Vec<V::Saved>> {
        let ids = self.chunks.get(&pos)?;
        let saved = ids.iter().filter_map(|id| self.all.get(id));
        Some(saved.filter(|v| !v.carried()).map(V::saved).collect())
    }

    /// Drops the vehicles of a chunk that left memory.
    pub(crate) fn close(&mut self, pos: ChunkPos) {
        for id in self.chunks.remove(&pos).unwrap_or_default() {
            self.all.remove(&id);
        }
    }
}
