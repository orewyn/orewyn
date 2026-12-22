//! The biomes of a chunk: the noise biomes of the batch path, and the zoomed block biomes.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use super::TerrainGenerator;
use crate::biome::{ChunkBiomes, SearchMemory, TargetPoint, obfuscate_seed};
use crate::carver::ChunkPos;
use crate::density::Sampler;
use crate::state::Anchors;
use crate::volume::Volume;

/// The noise biome grids of the chunks that were made last, so that a neighbour made later
/// reads its margin from them.
// ponytail: a map that is cleared when it is full. Upgrade path: least recently used eviction.
#[derive(Default)]
pub(super) struct GridCache(RefCell<BTreeMap<(i32, i32), Grid>>);

/// The noise biomes of one chunk.
type Grid = Arc<Vec<Arc<str>>>;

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
    grid: Grid,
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
    fn biome_part(&self, (cx, cz): (i32, i32), (dx, dz): (i32, i32), anchors: Anchors) -> Part {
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
            let grid = Arc::new(self.quart_biomes(min, (size_x, size_z), anchors));
            return Part { grid, min, size_z };
        }
        let grid = Arc::new(self.noise_biomes(cx, cz, anchors));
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
        let anchors = Anchors::OVERWORLD;
        let mut parts = BTreeMap::new();
        for dx in -1..=1 {
            for dz in -1..=1 {
                let at = (cx + dx, cz + dz);
                parts.insert(at, self.biome_part(at, (dx, dz), anchors));
            }
        }
        let rows = (anchors.height / 4) as usize;
        let min_quart_y = anchors.min_y >> 2;
        ChunkBiomes::new(
            (cx, cz),
            (anchors.min_y, anchors.height),
            obfuscate_seed(self.seed),
            |qx, qy, qz| {
                let row = ((qy - min_quart_y).max(0) as usize).min(rows - 1);
                let part = &parts[&(qx >> 2, qz >> 2)];
                let (x, z) = ((qx - part.min.0) as usize, (qz - part.min.1) as usize);
                Arc::clone(&part.grid[row + (x * part.size_z + z) * rows])
            },
        )
    }

    /// `createResolverForChunk`: the noise biomes of a chunk, 4 by 96 by 4 quarts sampled
    /// over a volume as vanilla does.
    pub(super) fn noise_biomes(&self, cx: i32, cz: i32, anchors: Anchors) -> Vec<Arc<str>> {
        self.quart_biomes((cx * 4, cz * 4), (4, 4), anchors)
    }

    /// The noise biomes of `size_x` by `size_z` quart columns from the quart `(x, z)`, over
    /// the whole height, ordered by X, then Z, then Y.
    fn quart_biomes(
        &self,
        (x, z): (i32, i32),
        (size_x, size_z): (usize, usize),
        anchors: Anchors,
    ) -> Vec<Arc<str>> {
        let rows = (anchors.height / 4) as usize;
        let mut volume = Volume::new([size_x, rows, size_z], [x * 4, anchors.min_y, z * 4]);
        (volume.step_x, volume.step_y, volume.step_z) = (4, 4, 4);
        let values = Sampler::sample_volumes(&self.climate.0, &volume);
        let mut last = SearchMemory::default();
        (0..volume.size())
            .map(|i| {
                let target = TargetPoint::from_floats([0, 1, 2, 3, 4, 5].map(|k| values[k][i]));
                Arc::clone(self.biome_source.find_near(target, &mut last))
            })
            .collect()
    }
}
