//! The biomes of a chunk: the noise biomes of the batch path, and the zoomed block biomes.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use super::TerrainGenerator;
use crate::biome::{ChunkBiomes, obfuscate_seed};
use crate::volume::Volume;

/// The noise biome grids of the chunks that were asked for last. A chunk reads the grids of its
/// eight neighbours, so a worker that makes chunks near each other computes each grid about once.
// ponytail: a map that is cleared when it is full. Upgrade path: least recently used eviction.
#[derive(Default)]
pub(super) struct GridCache(RefCell<BTreeMap<(i32, i32), Arc<Grid>>>);

/// The noise biomes of one chunk: its distinct biomes, and for each quart which of them it has.
/// A chunk has a handful of biomes, so a quart takes 2 bytes and not the 16 of a shared name:
/// a full cache is 0.8 MB for each worker instead of 12.6 MB
/// ([ADR 0211](../../../../docs/adr/0211-tables-are-shared-and-chunks-are-packed.md)).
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

impl TerrainGenerator {
    /// [`Self::noise_biomes`] of a chunk, from the cache when a neighbour already asked for it.
    fn cached_biomes(&self, cx: i32, cz: i32) -> Arc<Grid> {
        if let Some(grid) = self.grids.0.borrow().get(&(cx, cz)) {
            return Arc::clone(grid);
        }
        let grid = Arc::new(self.noise_biomes(cx, cz));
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
        for dx in -1..=1 {
            for dz in -1..=1 {
                grids.insert((cx + dx, cz + dz), self.cached_biomes(cx + dx, cz + dz));
            }
        }
        let rows = (extent.height / 4) as usize;
        let min_quart_y = extent.min_y >> 2;
        ChunkBiomes::new(
            (cx, cz),
            (extent.min_y, extent.height),
            obfuscate_seed(self.seed),
            |qx, qy, qz| {
                let row = ((qy - min_quart_y).max(0) as usize).min(rows - 1);
                let grid = &grids[&(qx >> 2, qz >> 2)];
                grid.get(row + ((qx & 3) as usize * 4 + (qz & 3) as usize) * rows)
            },
        )
    }

    /// `createResolverForChunk`: the noise biomes of a chunk, 4 by 4 quarts for each quart of the
    /// dimension's height, sampled over a volume as vanilla does.
    pub(super) fn noise_biomes(&self, cx: i32, cz: i32) -> Grid {
        let extent = self.stem.dimension;
        let rows = (extent.height / 4) as usize;
        let mut volume = Volume::new([4, rows, 4], [cx * 16, extent.min_y, cz * 16]);
        (volume.step_x, volume.step_y, volume.step_z) = (4, 4, 4);
        Grid::new(&self.biomes.grid(&volume))
    }
}
