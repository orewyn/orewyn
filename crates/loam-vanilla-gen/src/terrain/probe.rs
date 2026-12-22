//! Many biome lookups in a row. A probe keeps one density evaluator, so lookups in one column
//! compute the climate that does not depend on Y once, which is five of the six values in
//! the overworld. The answers are those of [`TerrainGenerator::biome_at_quart`].

use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::sync::Arc;

use super::TerrainGenerator;
use crate::biome::{BiomeFilter, SearchMemory, TargetPoint};
use crate::density::Session;

/// Biome lookups of one terrain that share their work.
pub struct BiomeProbe<'a> {
    terrain: &'a TerrainGenerator,
    climate: Session<'a, 6>,
    /// The last leaf found. It only prunes the next search and never changes its answer.
    hint: SearchMemory,
    /// Whether only the depth, of the six climate values, changes with Y.
    flat: bool,
}

/// The index of the depth among the climate functions.
const DEPTH: usize = 4;

impl TerrainGenerator {
    /// A probe for biome lookups near each other.
    #[must_use]
    pub fn biome_probe(&self) -> BiomeProbe<'_> {
        BiomeProbe {
            terrain: self,
            climate: Session::new(&self.climate.0),
            hint: SearchMemory::default(),
            flat: (0..6).all(|i| i == DEPTH || self.climate.0[i].is_flat()),
        }
    }

    /// The filter of the biomes in `biomes`, for [`BiomeProbe::column_may_hold`].
    #[must_use]
    pub fn biome_filter(&self, biomes: &BTreeSet<String>) -> BiomeFilter {
        self.biome_source.filter(|b| biomes.contains(b))
    }
}

impl<'a> BiomeProbe<'a> {
    fn target(&mut self, qx: i32, qy: i32, qz: i32) -> TargetPoint {
        TargetPoint::from_floats(self.climate.values(qx << 2, qy << 2, qz << 2))
    }

    /// The biome at a quart position.
    pub fn biome(&mut self, qx: i32, qy: i32, qz: i32) -> &'a Arc<str> {
        let target = self.target(qx, qy, qz);
        self.terrain.biome_source.find_near(target, &mut self.hint)
    }

    /// The biome at a quart position, keeping the search memory between calls as one vanilla
    /// thread does, which decides ties.
    pub(crate) fn biome_with_memory(
        &mut self,
        qx: i32,
        qy: i32,
        qz: i32,
        memory: &mut SearchMemory,
    ) -> &'a str {
        let target = self.target(qx, qy, qz);
        self.terrain.biome_source.find(target, memory)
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
        if !self.flat {
            return self.any_in_column((qx, qz), qys, accepts);
        }
        let target = self.target(qx, *qys.start(), qz);
        self.terrain.biome_source.may_find(filter, target)
    }

    /// Whether `accepts` holds for the biome of some quart of the column `(qx, qz)` with a
    /// quart Y in `qys`.
    pub fn any_in_column(
        &mut self,
        (qx, qz): (i32, i32),
        qys: RangeInclusive<i32>,
        mut accepts: impl FnMut(&str) -> bool,
    ) -> bool {
        qys.into_iter().any(|qy| accepts(self.biome(qx, qy, qz)))
    }
}
