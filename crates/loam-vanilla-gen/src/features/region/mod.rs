//! `WorldGenRegion`: the chunks that features read and write, with their heightmaps and biomes.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

mod height;
mod query;

use self::height::{prime, update_height};
use super::heightmap::{HeightPredicates, Heightmap};
use super::registry::{State, StateRegistry, flag};
use super::tags::Tags;
use crate::biome::ChunkBiomes;
use crate::data::DataError;

/// The lowest block Y of the overworld.
pub const MIN_Y: i32 = -64;
/// The number of blocks from the lowest Y up.
pub const HEIGHT: i32 = 384;

/// What the region shares between chunks.
pub struct Shared {
    /// The block states.
    pub registry: StateRegistry,
    /// The block tags.
    pub blocks: Tags,
    /// The fluid tags.
    pub fluids: Tags,
    /// The heightmap predicates.
    pub heights: HeightPredicates,
}

impl Shared {
    /// Reads the registry and the tags of the extracted data in `vanilla_dir`.
    ///
    /// # Errors
    /// When a report is missing or malformed.
    pub fn load(vanilla_dir: &Path) -> Result<Self, DataError> {
        let registry = StateRegistry::load(vanilla_dir)?;
        let blocks = Tags::load(vanilla_dir, "block");
        let fluids = Tags::load(vanilla_dir, "fluid");
        let heights = HeightPredicates::new(&registry, &blocks);
        Ok(Self {
            registry,
            blocks,
            fluids,
            heights,
        })
    }
}

/// One chunk's blocks, biomes and heightmaps.
pub struct ChunkData {
    states: Vec<State>,
    biomes: Arc<ChunkBiomes>,
    heightmaps: [Option<Vec<i16>>; 6],
    /// Positions of blocks that vanilla marks for post processing, as block coordinates.
    pub post_process: Vec<[i32; 3]>,
}

impl ChunkData {
    /// A chunk from its states, indexed `((y - MIN_Y) * 16 + z) * 16 + x`.
    #[must_use]
    pub fn new(states: Vec<State>, biomes: Arc<ChunkBiomes>) -> Self {
        Self {
            states,
            biomes,
            heightmaps: Default::default(),
            post_process: Vec::new(),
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
}

fn index(x: i32, y: i32, z: i32) -> usize {
    (((y - MIN_Y) as usize * 16) + (z & 15) as usize) * 16 + (x & 15) as usize
}

impl Region {
    /// An empty region.
    #[must_use]
    pub fn new(shared: Arc<Shared>, seed: i64) -> Self {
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
        }
    }

    /// Adds a chunk.
    pub fn insert(&mut self, pos: (i32, i32), chunk: ChunkData) {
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

    /// Whether `y` is inside the build height.
    #[must_use]
    pub fn in_height(y: i32) -> bool {
        (MIN_Y..MIN_Y + HEIGHT).contains(&y)
    }

    /// The block state at a position; void air outside the height or the region.
    #[must_use]
    pub fn get(&self, x: i32, y: i32, z: i32) -> State {
        if !Self::in_height(y) {
            return self.void_air;
        }
        self.chunks
            .get(&(x >> 4, z >> 4))
            .map_or(self.void_air, |c| c.states[index(x, y, z)])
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
        if !Self::in_height(y) {
            return true;
        }
        let shared = Arc::clone(&self.shared);
        let Some(chunk) = self.chunks.get_mut(&(x >> 4, z >> 4)) else {
            return false;
        };
        chunk.states[index(x, y, z)] = state;
        // Only the worldgen heightmaps follow block changes while a chunk is being generated.
        for map in [Heightmap::WorldSurfaceWg, Heightmap::OceanFloorWg] {
            if let Some(h) = chunk.heightmaps[map.index()].as_mut() {
                update_height(h, &shared, &chunk.states, map, x & 15, y, z & 15, state);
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
        let y = y.clamp(MIN_Y, MIN_Y + HEIGHT - 1);
        self.chunks.get(&(x >> 4, z >> 4)).map_or_else(
            || Arc::from("minecraft:plains"),
            |c| c.biomes.biome(x, y, z),
        )
    }

    /// `getHeight(type, x, z)`: the Y of the first block above the highest that counts, as
    /// `WorldGenRegion.getHeight` returns it (one more than the highest taken block).
    pub fn height(&mut self, map: Heightmap, x: i32, z: i32) -> i32 {
        let shared = Arc::clone(&self.shared);
        let Some(chunk) = self.chunks.get_mut(&(x >> 4, z >> 4)) else {
            return MIN_Y;
        };
        if chunk.heightmaps[map.index()].is_none() {
            chunk.heightmaps[map.index()] = Some(prime(&shared, &chunk.states, map));
        }
        let h = chunk.heightmaps[map.index()]
            .as_ref()
            .map_or(0, |h| h[((z & 15) * 16 + (x & 15)) as usize]);
        i32::from(h) + MIN_Y
    }
}

impl Region {
    /// Whether the state at a position has a flag.
    #[must_use]
    pub fn has(&self, x: i32, y: i32, z: i32, flag: u64) -> bool {
        self.shared.registry.has(self.get(x, y, z), flag)
    }

    /// `isAir` at a position.
    #[must_use]
    pub fn is_air(&self, x: i32, y: i32, z: i32) -> bool {
        self.has(x, y, z, flag::AIR)
    }
}

impl Region {
    /// `section.setBlockState(..., false)`: a write that skips the heightmaps, as ore placement does.
    pub fn set_raw(&mut self, x: i32, y: i32, z: i32, state: State) {
        if !Self::in_height(y) {
            return;
        }
        if let Some(chunk) = self.chunks.get_mut(&(x >> 4, z >> 4)) {
            chunk.states[index(x, y, z)] = state;
        }
    }
}

impl Region {
    /// Keeps the chunks for which `keep` is true.
    pub fn retain(&mut self, keep: impl Fn((i32, i32)) -> bool) {
        self.chunks.retain(|p, _| keep(*p));
    }
}
