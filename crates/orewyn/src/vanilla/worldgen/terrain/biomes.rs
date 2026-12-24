//! The biomes of a chunk: the noise biomes of the batch path, and the zoomed block biomes.

use crate::vanilla::worldgen::math::java;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use super::TerrainGenerator;
use crate::vanilla::worldgen::biome::{ChunkBiomes, obfuscate_seed};
use crate::vanilla::worldgen::carver::ChunkPos;
use crate::vanilla::worldgen::volume::Volume;

/// The noise biome grids of the chunks that were made last, so that a neighbour made later
/// reads its margin from them.
// ponytail: a map that is cleared when it is full. Upgrade path: least recently used eviction.
#[derive(Default)]
pub(super) struct GridCache(RefCell<BTreeMap<(i32, i32), Arc<Grid>>>);

/// The noise biomes of one chunk: its distinct biomes, and for each quart which of them it has.
/// A chunk has a handful of biomes, so a quart takes 2 bytes and not the 16 of a shared name:
/// a full cache is 0.8 MB for each worker instead of 12.6 MB
/// ([ADR 0266](../../../../../docs/adr/0266-tables-are-shared-and-chunks-are-packed.md)).
pub(super) struct Grid {
    biomes: Vec<Arc<str>>,
    quarts: Vec<u16>,
}

impl Grid {
    /// The grid of the biomes of every quart, in the order of the volume.
    fn new(of_quarts: &[Arc<str>]) -> Self {
        let mut grid = Self {
            biomes: Vec::new(),
            quarts: Vec::with_capacity(of_quarts.len()),
        };
        for biome in of_quarts {
            grid.push(biome);
        }
        grid
    }

    /// Adds the biome of the next quart. The biome before is the likely one, so it is tried
    /// first.
    fn push(&mut self, biome: &Arc<str>) {
        let same = |known: &Arc<str>| Arc::ptr_eq(known, biome) || **known == **biome;
        let last = self.quarts.last().copied().unwrap_or(0);
        let found = match self.biomes.get(usize::from(last)) {
            Some(known) if same(known) => Some(usize::from(last)),
            _ => self.biomes.iter().position(same),
        };
        let index = found.unwrap_or_else(|| {
            self.biomes.push(Arc::clone(biome));
            self.biomes.len() - 1
        });
        // A grid of the overworld has 1,536 quarts, so an index always fits.
        self.quarts.push(u16::try_from(index).unwrap_or(u16::MAX));
    }

    /// The biome of quart `i`.
    fn get(&self, i: usize) -> Arc<str> {
        Arc::clone(&self.biomes[usize::from(self.quarts[i])])
    }
}

/// Grids kept before the cache starts again.
const GRIDS: usize = 512;

/// The biomes of the chunks that carvers start from. A chunk asks the 289 around it, and its
/// neighbour asks 272 of the same ones.
#[derive(Default)]
pub(super) struct SourceBiomes(RefCell<BTreeMap<(i32, i32), Arc<str>>>);

/// Source biomes kept before the cache starts again.
const SOURCES: usize = 8192;

impl TerrainGenerator {
    /// The biome that picks the carvers of a source chunk: its lowest corner, at Y 0.
    pub(super) fn source_biome(&self, source: ChunkPos) -> Arc<str> {
        let key = (source.x, source.z);
        if let Some(biome) = self.source_biomes.0.borrow().get(&key) {
            return Arc::clone(biome);
        }
        let biome = self.biome_at_quart(source.x * 4, 0, source.z * 4);
        let mut cache = self.source_biomes.0.borrow_mut();
        if cache.len() >= SOURCES {
            cache.clear();
        }
        cache.insert(key, Arc::clone(&biome));
        biome
    }

    /// The noise biomes of chunk `(cx, cz)`, from the cache when it is there. A neighbour's
    /// margin reads the whole grid of the chunk, since an exact tie between two biomes is
    /// decided by the order of the search, which must be the same whoever asks.
    fn cached_grid(&self, (cx, cz): (i32, i32)) -> Arc<Grid> {
        if let Some(grid) = self.grids.0.borrow().get(&(cx, cz)) {
            return Arc::clone(grid);
        }
        let grid = Arc::new(Grid::new(&self.blended_biomes((cx, cz))));
        let mut cache = self.grids.0.borrow_mut();
        if cache.len() >= GRIDS {
            cache.clear();
        }
        cache.insert((cx, cz), Arc::clone(&grid));
        grid
    }

    /// The block biomes of one chunk (vanilla's `CachedChunkBiomeResolver`): the zoomed noise
    /// biomes, one for each block position.
    #[must_use]
    pub fn chunk_biomes(&self, cx: i32, cz: i32) -> ChunkBiomes {
        let extent = self.stem.dimension;
        let mut grids = BTreeMap::new();
        for x in cx - 1..=cx + 1 {
            for z in cz - 1..=cz + 1 {
                grids.insert((x, z), self.cached_grid((x, z)));
            }
        }
        let rows = java::index(extent.height / 4);
        let min_quart_y = extent.min_y >> 2;
        ChunkBiomes::new(
            (cx, cz),
            (extent.min_y, extent.height),
            obfuscate_seed(self.seed),
            |qx, qy, qz| {
                let row = java::index((qy - min_quart_y).max(0)).min(rows - 1);
                let (x, z) = (java::index(qx & 3), java::index(qz & 3));
                grids[&(qx >> 2, qz >> 2)].get(row + (x * 4 + z) * rows)
            },
        )
    }

    /// `createResolverForChunk`: the noise biomes of a chunk, 4 by 4 quarts for each quart of the
    /// dimension's height, sampled over a volume as vanilla does, ordered by X, then Z, then Y.
    pub(super) fn climate_biomes(&self, cx: i32, cz: i32) -> Vec<Arc<str>> {
        let extent = self.stem.dimension;
        let rows = java::index(extent.height / 4);
        let mut volume = Volume::new([4, rows, 4], [cx * 16, extent.min_y, cz * 16]);
        (volume.step_x, volume.step_y, volume.step_z) = (4, 4, 4);
        self.biomes.grid(&volume)
    }
}
