//! Many biome lookups in a row. A probe keeps one density evaluator, so lookups in one column
//! compute the climate that does not depend on Y once, which is five of the six values in
//! the overworld. The answers are those of [`TerrainGenerator::biome_at_quart`].

use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::sync::Arc;

use super::TerrainGenerator;
use crate::vanilla::worldgen::biome::{BiomeFilter, BiomeSource, SearchMemory, TargetPoint};
use crate::vanilla::worldgen::density::Session;

/// Biome lookups of one terrain that share their work.
pub struct BiomeProbe<'a> {
    terrain: &'a TerrainGenerator,
    /// `None` for a biome source without a climate search, which is asked point by point.
    search: Option<Search<'a>>,
}

struct Search<'a> {
    climate: Session<'a, 6>,
    source: &'a BiomeSource,
    /// The last leaf found. It only prunes the next search and never changes its answer.
    hint: SearchMemory,
    /// Whether only the depth, of the six climate values, changes with Y.
    flat: bool,
}

/// The index of the depth among the climate functions.
const DEPTH: usize = 4;

impl Search<'_> {
    fn target(&mut self, qx: i32, qy: i32, qz: i32) -> TargetPoint {
        TargetPoint::from_floats(self.climate.values(qx << 2, qy << 2, qz << 2))
    }
}

impl TerrainGenerator {
    /// A probe for biome lookups near each other.
    #[must_use]
    pub fn biome_probe(&self) -> BiomeProbe<'_> {
        let search = self
            .biomes
            .climate_search()
            .map(|(climate, source)| Search {
                climate: Session::new(climate),
                source,
                hint: SearchMemory::default(),
                flat: (0..6).all(|i| i == DEPTH || climate[i].is_flat()),
            });
        BiomeProbe {
            terrain: self,
            search,
        }
    }

    /// The filter of the biomes in `biomes`, for [`BiomeProbe::column_may_hold`].
    #[must_use]
    pub fn biome_filter(&self, biomes: &BTreeSet<String>) -> BiomeFilter {
        self.biomes
            .climate_search()
            .map(|(_, source)| source.filter(|b| biomes.contains(b)))
            .unwrap_or_default()
    }
}

impl BiomeProbe<'_> {
    /// The biome at a quart position.
    pub fn biome(&mut self, qx: i32, qy: i32, qz: i32) -> Arc<str> {
        let Some(search) = &mut self.search else {
            return self.terrain.biome_at_quart(qx, qy, qz);
        };
        let target = search.target(qx, qy, qz);
        Arc::clone(search.source.find_near(target, &mut search.hint))
    }

    /// The biome at a quart position, keeping the search memory between calls as one vanilla
    /// thread does, which decides ties.
    pub(crate) fn biome_with_memory(
        &mut self,
        qx: i32,
        qy: i32,
        qz: i32,
        memory: &mut SearchMemory,
    ) -> Arc<str> {
        let Some(search) = &mut self.search else {
            return self.terrain.biomes.biome_remembering(qx, qy, qz, memory);
        };
        let target = search.target(qx, qy, qz);
        Arc::from(search.source.find(target, memory))
    }

    /// Whether a biome of `filter`, which holds the biomes that `accepts` holds for, can be
    /// in the column `(qx, qz)` at a quart Y in `qys`. `false` is certain. Where only the
    /// depth changes with Y, which is so in the overworld, this takes one climate sample
    /// and no height; elsewhere it looks at every quart.
    pub fn column_may_hold(
        &mut self,
        filter: &BiomeFilter,
        (qx, qz): (i32, i32),
        qys: RangeInclusive<i32>,
        accepts: impl FnMut(&str) -> bool,
    ) -> bool {
        let Some(search) = self.search.as_mut().filter(|s| s.flat) else {
            return self.any_in_column((qx, qz), qys, accepts);
        };
        let target = search.target(qx, *qys.start(), qz);
        search.source.may_find(filter, target)
    }

    /// Whether `accepts` holds for the biome of some quart of the column `(qx, qz)` with a
    /// quart Y in `qys`.
    pub fn any_in_column(
        &mut self,
        (qx, qz): (i32, i32),
        qys: RangeInclusive<i32>,
        mut accepts: impl FnMut(&str) -> bool,
    ) -> bool {
        qys.into_iter().any(|qy| accepts(&self.biome(qx, qy, qz)))
    }
}
