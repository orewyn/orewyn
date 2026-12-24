//! The in-memory index: the loaded chunks, their changes and their tickets.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::poi::poi_type;

use super::chunk::{PoiChunk, PoiRecord, relative};

/// The points of interest of the loaded chunks of one dimension, or one region of it.
#[derive(Debug, Default)]
pub struct PoiIndex {
    /// Keyed by `(z, x)`, the order vanilla visits chunks in.
    pub(super) chunks: BTreeMap<(i32, i32), PoiChunk>,
    dirty: BTreeSet<(i32, i32)>,
    data_version: Option<i32>,
}

/// The index key and section y of a block.
fn place(pos: BlockPos) -> ((i32, i32), i32) {
    (
        (pos.z.div_euclid(16), pos.x.div_euclid(16)),
        pos.y.div_euclid(16),
    )
}

impl PoiIndex {
    /// An empty index whose new chunks are written with `data_version`.
    #[must_use]
    pub fn new(data_version: i32) -> Self {
        Self {
            data_version: Some(data_version),
            ..Self::default()
        }
    }

    /// Takes in the chunk at `(x, z)`, replacing what is held for it.
    pub fn load_chunk(&mut self, x: i32, z: i32, chunk: PoiChunk) {
        self.chunks.insert((z, x), chunk);
        self.dirty.remove(&(z, x));
    }

    /// Drops the chunk at `(x, z)`. Returns it with whether it changed since
    /// [`Self::take_dirty`], so that the caller saves it.
    pub fn unload_chunk(&mut self, x: i32, z: i32) -> Option<(PoiChunk, bool)> {
        let changed = self.dirty.remove(&(z, x));
        Some((self.chunks.remove(&(z, x))?, changed))
    }

    /// The chunk at `(x, z)`.
    #[must_use]
    pub fn chunk(&self, x: i32, z: i32) -> Option<&PoiChunk> {
        self.chunks.get(&(z, x))
    }

    /// The `(x, z)` of the chunks changed since the last call, to be saved.
    pub fn take_dirty(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.dirty)
            .into_iter()
            .map(|(z, x)| (x, z))
            .collect()
    }

    /// The point at `pos`.
    #[must_use]
    pub fn get(&self, pos: BlockPos) -> Option<&PoiRecord> {
        let (key, y) = place(pos);
        let section = self.chunks.get(&key)?.sections.get(&y)?;
        section.records.get(&relative(pos))
    }

    /// Adds a point of type `kind` with all its tickets free. Returns `false`,
    /// and changes nothing, if that type is already there or is not a type.
    pub fn add(&mut self, pos: BlockPos, kind: &str) -> bool {
        let Some(known) = poi_type(kind) else {
            return false;
        };
        let kind = format!("minecraft:{}", known.name);
        if self.get(pos).is_some_and(|r| r.kind == kind) {
            return false;
        }
        let (key, y) = place(pos);
        let data_version = self.data_version;
        let chunk = self.chunks.entry(key).or_insert_with(|| PoiChunk {
            data_version,
            sections: BTreeMap::new(),
        });
        let section = chunk.sections.entry(y).or_default();
        // A section made here has no record the blocks do not have.
        section.valid = true;
        section.insert(PoiRecord {
            pos,
            kind,
            free_tickets: known.max_tickets,
        });
        self.dirty.insert(key);
        true
    }

    /// Removes the point at `pos`. Returns whether there was one.
    pub fn remove(&mut self, pos: BlockPos) -> bool {
        let (key, y) = place(pos);
        let removed = self
            .chunks
            .get_mut(&key)
            .and_then(|c| c.sections.get_mut(&y))
            .and_then(|s| s.records.remove(&relative(pos)))
            .is_some();
        if removed {
            self.dirty.insert(key);
        }
        removed
    }

    /// Takes one ticket of the point at `pos`. `false` if none is free or there is no point.
    pub fn claim(&mut self, pos: BlockPos) -> bool {
        self.change(pos, |r| (r.free_tickets > 0).then(|| r.free_tickets - 1))
    }

    /// Gives one ticket back. `false` if all are free or there is no point.
    pub fn release(&mut self, pos: BlockPos) -> bool {
        self.change(pos, |r| {
            let max = poi_type(&r.kind)?.max_tickets;
            (r.free_tickets < max).then(|| r.free_tickets + 1)
        })
    }

    fn change(&mut self, pos: BlockPos, new: impl FnOnce(&PoiRecord) -> Option<i32>) -> bool {
        let (key, y) = place(pos);
        let Some(record) = self
            .chunks
            .get_mut(&key)
            .and_then(|c| c.sections.get_mut(&y))
            .and_then(|s| s.records.get_mut(&relative(pos)))
        else {
            return false;
        };
        let Some(tickets) = new(record) else {
            return false;
        };
        record.free_tickets = tickets;
        self.dirty.insert(key);
        true
    }
}
