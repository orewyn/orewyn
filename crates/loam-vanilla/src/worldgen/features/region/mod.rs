//! `WorldGenRegion`: the chunks that features read and write, with their heightmaps and biomes.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use loam_world::Compound;

mod block_entity;
mod changes;
mod height;
mod notes;
mod packed;
mod query;
mod random;
mod shared;

pub use changes::ChunkChanges;
pub use packed::PackedChunk;
pub use random::LEVEL_RANDOM;
pub use shared::Shared;

use self::height::{prime, update_height};
use super::heightmap::Heightmap;
use super::registry::State;
use crate::worldgen::biome::ChunkBiomes;
use crate::worldgen::state::Anchors;
use loam_world::Dimension;

/// One chunk's blocks, biomes and heightmaps.
#[derive(Clone)]
pub struct ChunkData {
    states: Vec<State>,
    biomes: Arc<ChunkBiomes>,
    heightmaps: [Option<Vec<i16>>; 6],
    /// Positions of blocks that vanilla marks for post processing, as block coordinates.
    pub post_process: Vec<[i32; 3]>,
    block_entities: BTreeMap<[i32; 3], Compound>,
    notes: BTreeMap<[i32; 3], [i32; 2]>,
}

impl ChunkData {
    /// The biomes of the chunk.
    #[must_use]
    pub fn biomes(&self) -> &ChunkBiomes {
        &self.biomes
    }

    /// A chunk from its states, indexed `((y - min_y) * 16 + z) * 16 + x`, over the whole height
    /// of the dimension.
    #[must_use]
    pub fn new(states: Vec<State>, biomes: Arc<ChunkBiomes>) -> Self {
        Self {
            states,
            biomes,
            heightmaps: Default::default(),
            post_process: Vec::new(),
            block_entities: BTreeMap::new(),
            notes: BTreeMap::new(),
        }
    }
}

/// The chunks around the chunk being decorated.
pub struct Region {
    /// The shared registries.
    pub shared: Arc<Shared>,
    /// The world seed.
    pub seed: i64,
    chunks: BTreeMap<(i32, i32), ChunkData>,
    /// The chunk being decorated: writes land in the 3 by 3 chunks around it.
    pub center: (i32, i32),
    /// `isAir` of void air, the block outside the height.
    void_air: State,
    extent: Dimension,
    anchors: Anchors,
    level_random: random::LevelRandom,
    /// What structure pieces have placed once, for a world that is decorated in one order.
    placed_once: Option<BTreeSet<[i32; 3]>>,
}

/// The index of a block in the states of a chunk that starts at `min_y`.
fn index(min_y: i32, x: i32, y: i32, z: i32) -> usize {
    (((y - min_y) as usize * 16) + (z & 15) as usize) * 16 + (x & 15) as usize
}

impl Region {
    /// An empty region of a dimension of `extent`, whose features resolve vertical anchors
    /// against `anchors`.
    #[must_use]
    pub fn new(shared: Arc<Shared>, seed: i64, extent: Dimension, anchors: Anchors) -> Self {
        let void_air = shared
            .registry
            .default_state("minecraft:void_air")
            .unwrap_or(0);
        Self {
            shared,
            seed,
            chunks: BTreeMap::new(),
            center: (0, 0),
            void_air,
            extent,
            anchors,
            level_random: random::LevelRandom::default(),
            placed_once: None,
        }
    }

    /// Adds a chunk as the terrain step leaves it. The `_WG` heightmaps are taken now, because
    /// no later write changes them.
    pub fn insert(&mut self, pos: (i32, i32), mut chunk: ChunkData) {
        for map in [Heightmap::WorldSurfaceWg, Heightmap::OceanFloorWg] {
            chunk.heightmaps[map.index()] =
                Some(prime(&self.shared, &chunk.states, self.extent, map));
        }
        self.chunks.insert(pos, chunk);
    }

    /// The chunk data at a position.
    #[must_use]
    pub fn chunk(&self, pos: (i32, i32)) -> Option<&ChunkData> {
        self.chunks.get(&pos)
    }

    /// The chunk data at a position, to change.
    pub fn chunk_mut(&mut self, pos: (i32, i32)) -> Option<&mut ChunkData> {
        self.chunks.get_mut(&pos)
    }

    /// The lowest block Y of the dimension.
    #[must_use]
    pub fn min_y(&self) -> i32 {
        self.extent.min_y
    }

    /// The highest block Y of the dimension.
    #[must_use]
    pub fn max_y(&self) -> i32 {
        self.extent.min_y + self.extent.height - 1
    }

    /// `WorldGenerationContext`: what vertical anchors resolve against.
    #[must_use]
    pub fn anchors(&self) -> Anchors {
        self.anchors
    }

    /// Whether `y` is inside the build height.
    #[must_use]
    pub fn in_height(&self, y: i32) -> bool {
        (self.min_y()..=self.max_y()).contains(&y)
    }

    /// The block state at a position; void air outside the height or the region.
    #[must_use]
    pub fn get(&self, x: i32, y: i32, z: i32) -> State {
        if !self.in_height(y) {
            return self.void_air;
        }
        self.chunks
            .get(&(x >> 4, z >> 4))
            .map_or(self.void_air, |c| {
                c.states[index(self.extent.min_y, x, y, z)]
            })
    }

    /// `ensureCanWrite`: whether a position is in the 3 by 3 chunks around the centre.
    #[must_use]
    pub fn can_write(&self, x: i32, z: i32) -> bool {
        (x >> 4).abs_diff(self.center.0) <= 1 && (z >> 4).abs_diff(self.center.1) <= 1
    }

    /// `setBlock(pos, state, flags)`: false when the position cannot be written.
    pub fn set(&mut self, x: i32, y: i32, z: i32, state: State) -> bool {
        if !self.can_write(x, z) {
            return false;
        }
        if !self.in_height(y) {
            return true;
        }
        let shared = Arc::clone(&self.shared);
        let extent = self.extent;
        let Some(chunk) = self.chunks.get_mut(&(x >> 4, z >> 4)) else {
            return false;
        };
        let at = index(extent.min_y, x, y, z);
        let old = std::mem::replace(&mut chunk.states[at], state);
        let same_block = shared.registry.name(old) == shared.registry.name(state);
        // A block keeps its entity (a chest its loot) when only its state changes.
        if !same_block {
            chunk.replace_block_entity([x, y, z], shared.registry.new_block_entity(state));
        }
        // Every status from `terrain` on keeps the final heightmaps and not the `_WG` ones
        // (`ChunkStatus.heightmapsAfter`). A map that is not primed yet needs no update.
        for map in [
            Heightmap::WorldSurface,
            Heightmap::OceanFloor,
            Heightmap::MotionBlocking,
            Heightmap::MotionBlockingNoLeaves,
        ] {
            if let Some(h) = chunk.heightmaps[map.index()].as_mut() {
                update_height(
                    h,
                    &shared,
                    &chunk.states,
                    extent,
                    map,
                    x & 15,
                    y,
                    z & 15,
                    state,
                );
            }
        }
        true
    }

    /// `markPosForPostProcessing`.
    pub fn mark(&mut self, x: i32, y: i32, z: i32) {
        if let Some(chunk) = self.chunks.get_mut(&(x >> 4, z >> 4)) {
            chunk.post_process.push([x, y, z]);
        }
    }

    /// The biome name at a block position.
    #[must_use]
    pub fn biome(&self, x: i32, y: i32, z: i32) -> Arc<str> {
        let y = y.clamp(self.min_y(), self.max_y());
        self.chunks.get(&(x >> 4, z >> 4)).map_or_else(
            || Arc::from("minecraft:plains"),
            |c| c.biomes.biome(x, y, z),
        )
    }
}

impl Region {
    /// `section.setBlockState(..., false)`: a write that skips the heightmaps, as ore placement does.
    pub fn set_raw(&mut self, x: i32, y: i32, z: i32, state: State) {
        if !self.in_height(y) {
            return;
        }
        let min_y = self.min_y();
        if let Some(chunk) = self.chunks.get_mut(&(x >> 4, z >> 4)) {
            chunk.states[index(min_y, x, y, z)] = state;
        }
    }

    /// Keeps the chunks for which `keep` is true.
    pub fn retain(&mut self, keep: impl Fn((i32, i32)) -> bool) {
        self.chunks.retain(|p, _| keep(*p));
    }
}

#[cfg(test)]
mod tests;
