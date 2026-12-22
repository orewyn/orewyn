//! The biomes of a chunk: the noise biomes of the batch path, and the zoomed block biomes.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use super::TerrainGenerator;
use crate::worldgen::biome::{ChunkBiomes, obfuscate_seed};
use crate::worldgen::carver::ChunkPos;
use crate::worldgen::volume::Volume;

/// The noise biome grids of the chunks that were made last, so that a neighbour made later
/// reads its margin from them.
// ponytail: a map that is cleared when it is full. Upgrade path: least recently used eviction.
#[derive(Default)]
pub(super) struct GridCache(RefCell<BTreeMap<(i32, i32), Arc<Grid>>>);

/// The noise biomes of one chunk: its distinct biomes, and for each quart which of them it has.
/// A chunk has a handful of biomes, so a quart takes 2 bytes and not the 16 of a shared name:
/// a full cache is 0.8 MB for each worker instead of 12.6 MB
/// ([ADR 0241](../../../../../docs/adr/0241-tables-are-shared-and-chunks-are-packed.md)).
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

/// The noise biomes of a rectangle of quart columns.
struct Part {
    grid: Arc<Grid>,
    /// The quart X and Z of the first column.
    min: (i32, i32),
    size_z: usize,
}

/// The quarts of a neighbour at `d` chunks that the zoom of a chunk reads: the margin of one
/// quart on the near side, or all four of the chunk itself.
fn margin(d: i32) -> (i32, usize) {
    match d {
        -1 => (3, 1),
        1 => (0, 1),
        _ => (0, 4),
    }
}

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

    /// The noise biomes of chunk `(cx, cz)` that the chunk at `(dx, dz)` from it reads: its
    /// cached grid when there is one. The chunk itself is computed whole and cached.
    fn biome_part(&self, (cx, cz): (i32, i32), (dx, dz): (i32, i32)) -> Part {
        let whole = |grid| Part {
            grid,
            min: (cx * 4, cz * 4),
            size_z: 4,
        };
        if let Some(grid) = self.grids.0.borrow().get(&(cx, cz)) {
            return whole(Arc::clone(grid));
        }
        if (dx, dz) != (0, 0) {
            let ((x, size_x), (z, size_z)) = (margin(dx), margin(dz));
            let min = (cx * 4 + x, cz * 4 + z);
            let grid = Arc::new(self.quart_biomes(min, (size_x, size_z)));
            return Part { grid, min, size_z };
        }
        let grid = Arc::new(self.noise_biomes(cx, cz));
        let mut cache = self.grids.0.borrow_mut();
        if cache.len() >= GRIDS {
            cache.clear();
        }
        cache.insert((cx, cz), Arc::clone(&grid));
        whole(grid)
    }

    /// The block biomes of one chunk (vanilla's `CachedChunkBiomeResolver`): the zoomed noise
    /// biomes, one for each block position.
    #[must_use]
    pub fn chunk_biomes(&self, cx: i32, cz: i32) -> ChunkBiomes {
        let extent = self.stem.dimension;
        let mut parts = BTreeMap::new();
        for dx in -1..=1 {
            for dz in -1..=1 {
                let at = (cx + dx, cz + dz);
                parts.insert(at, self.biome_part(at, (dx, dz)));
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
                let part = &parts[&(qx >> 2, qz >> 2)];
                let (x, z) = ((qx - part.min.0) as usize, (qz - part.min.1) as usize);
                part.grid.get(row + (x * part.size_z + z) * rows)
            },
        )
    }

    /// `createResolverForChunk`: the noise biomes of a chunk, 4 by 4 quarts for each quart of the
    /// dimension's height, sampled over a volume as vanilla does.
    pub(super) fn noise_biomes(&self, cx: i32, cz: i32) -> Grid {
        self.quart_biomes((cx * 4, cz * 4), (4, 4))
    }

    /// The noise biomes of `size_x` by `size_z` quart columns from the quart `(x, z)`, over
    /// the whole height, ordered by X, then Z, then Y.
    fn quart_biomes(&self, (x, z): (i32, i32), (size_x, size_z): (usize, usize)) -> Grid {
        let extent = self.stem.dimension;
        let rows = (extent.height / 4) as usize;
        let mut volume = Volume::new([size_x, rows, size_z], [x * 4, extent.min_y, z * 4]);
        (volume.step_x, volume.step_y, volume.step_z) = (4, 4, 4);
        Grid::new(&self.biomes.grid(&volume))
    }
}
