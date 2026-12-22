//! The biomes of a chunk: the noise biomes of the batch path, and the zoomed block biomes.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use super::TerrainGenerator;
use super::bound::Bound;
use crate::biome::{ChunkBiomes, SearchMemory, TargetPoint, obfuscate_seed};
use crate::state::Anchors;
use crate::volume::Volume;

/// The noise biome grids of the chunks that were asked for last. A chunk reads the grids of its
/// eight neighbours, so a worker that makes chunks near each other computes each grid about once.
// ponytail: a map that is cleared when it is full. Upgrade path: least recently used eviction.
#[derive(Default)]
pub(super) struct GridCache(RefCell<BTreeMap<(i32, i32), Grid>>);

/// The noise biomes of one chunk.
type Grid = Arc<Vec<Arc<str>>>;

/// Grids kept before the cache starts again.
const GRIDS: usize = 512;

impl TerrainGenerator {
    /// [`Self::noise_biomes`] of a chunk, from the cache when a neighbour already asked for it.
    fn cached_biomes(&self, cx: i32, cz: i32, anchors: Anchors) -> Grid {
        if let Some(grid) = self.grids.0.borrow().get(&(cx, cz)) {
            return Arc::clone(grid);
        }
        let grid = Arc::new(self.noise_biomes(cx, cz, anchors));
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
        let anchors = Anchors::OVERWORLD;
        let mut grids = BTreeMap::new();
        for dx in -1..=1 {
            for dz in -1..=1 {
                grids.insert(
                    (cx + dx, cz + dz),
                    self.cached_biomes(cx + dx, cz + dz, anchors),
                );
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
                let grid = &grids[&(qx >> 2, qz >> 2)];
                Arc::clone(&grid[row + ((qx & 3) as usize * 4 + (qz & 3) as usize) * rows])
            },
        )
    }

    /// `createResolverForChunk`: the noise biomes of a chunk, 4 by 96 by 4 quarts sampled
    /// over a volume as vanilla does.
    pub(super) fn noise_biomes(&self, cx: i32, cz: i32, anchors: Anchors) -> Vec<Arc<str>> {
        let rows = (anchors.height / 4) as usize;
        let mut volume = Volume::new([4, rows, 4], [cx * 16, anchors.min_y, cz * 16]);
        (volume.step_x, volume.step_y, volume.step_z) = (4, 4, 4);
        let values: Vec<Vec<f32>> = self
            .climate
            .0
            .iter()
            .map(|sampler| Bound::sample_volume(sampler, &volume))
            .collect();
        (0..volume.size())
            .map(|i| {
                let target = TargetPoint::from_floats([0, 1, 2, 3, 4, 5].map(|k| values[k][i]));
                Arc::from(self.biome_source.find(target, &mut SearchMemory::default()))
            })
            .collect()
    }
}
