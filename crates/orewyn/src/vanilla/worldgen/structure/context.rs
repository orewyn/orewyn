//! What a generation point reads: terrain, heights, pools, and the biomes allowed.

use crate::vanilla::worldgen::math::java;
use std::collections::BTreeSet;

use serde_json::Value;

use super::geom::Pos;
use super::heights::{Heights, Surface};
use super::jigsaw::Ground;
use super::library::Library;
use crate::vanilla::worldgen::biome::BiomeFilter;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};
use crate::vanilla::worldgen::terrain::TerrainGenerator;

/// How much of a start is worked out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Detail {
    /// Whether it starts, and all its pieces.
    Pieces,
    /// Whether it starts (`findValidGenerationPoint`): a jigsaw start has its first piece only.
    Point,
}

/// `Structure.GenerationContext`, for one structure.
pub(crate) struct Context<'a> {
    pub(crate) terrain: &'a TerrainGenerator,
    pub(crate) heights: &'a Heights,
    pub(crate) library: &'a Library,
    pub(crate) biomes: &'a BTreeSet<String>,
    /// `biomes` as a filter of the terrain's biome source.
    pub(crate) filter: &'a BiomeFilter,
    pub(crate) detail: Detail,
}

impl Ground for Context<'_> {
    fn library(&self) -> &Library {
        self.library
    }

    fn first_free(&self, x: i32, z: i32, surface: Surface) -> i32 {
        self.heights.first_free(self.terrain, x, z, surface)
    }

    fn level(&self) -> (i32, i32) {
        Self::level(self)
    }
}

impl Context<'_> {
    /// The lowest and the highest block of the level (vanilla's `LevelHeightAccessor`).
    pub(crate) fn level(&self) -> (i32, i32) {
        let d = self.terrain.stem().dimension;
        (d.min_y, d.min_y + d.height - 1)
    }

    /// The least and the greatest answer of [`Heights::first_free`]: the bottom of the noise
    /// for an empty column, and the block above its top.
    pub(crate) fn first_free_range(&self) -> (i32, i32) {
        // A flat world's heights come from its layers, which fill the level.
        if self.terrain.flat().is_some() {
            let (min, max) = self.level();
            return (min, max + 1);
        }
        let a = self.terrain.anchors();
        (a.min_y, a.min_y + a.height)
    }

    /// `HeightProvider.sample` for a constant or a `uniform` provider, with the anchors of
    /// the generator (`WorldGenerationContext`).
    pub(crate) fn sample_height(
        &self,
        v: &Value,
        random: &mut LegacyRandom,
    ) -> Result<i32, DataError> {
        let anchors = self.terrain.anchors();
        let (min_y, above) = (anchors.min_y, anchors.min_y + anchors.height);
        let anchor = |a: &Value| -> Result<i32, DataError> {
            let n = |key: &str| a[key].as_i64().map(java::l2i);
            n("absolute")
                .or_else(|| n("above_bottom").map(|n| min_y + n))
                .or_else(|| n("below_top").map(|n| above - 1 - n))
                .ok_or_else(|| DataError::invalid("vertical anchor"))
        };
        match v["type"].as_str() {
            None => anchor(v),
            Some("minecraft:uniform") => {
                let (min, max) = (anchor(&v["min_inclusive"])?, anchor(&v["max_inclusive"])?);
                Ok(random.next_int_between_inclusive(min, max))
            }
            Some(other) => Err(DataError::invalid(format!("height provider {other}"))),
        }
    }

    /// Whether the biome at block `pos` is one of the structure's (`isValidBiome`).
    pub(crate) fn biome_allows(&self, pos: Pos) -> bool {
        let biome = self
            .terrain
            .biome_at_quart(pos[0] >> 2, pos[1] >> 2, pos[2] >> 2);
        self.biomes.contains(&*biome)
    }

    /// Whether [`Self::biome_allows`] can hold at `(x, z)` for some Y from `low` to `high`.
    /// `false` is certain. A terrain height costs a hundred times a biome, and most
    /// candidates of a search are in the wrong biome at every height, so a type asks this
    /// before it asks for a height.
    pub(crate) fn may_allow(&self, x: i32, z: i32, (low, high): (i32, i32)) -> bool {
        let quarts = (low >> 2)..=(high >> 2);
        let accepts = |b: &str| self.biomes.contains(b);
        self.terrain
            .biome_probe()
            .column_may_hold(self.filter, (x >> 2, z >> 2), quarts, accepts)
    }

    /// [`Self::may_allow`] for a point `above` blocks over a first free height of the column.
    pub(crate) fn may_allow_over_surface(&self, x: i32, z: i32, above: i32) -> bool {
        let (low, high) = self.first_free_range();
        self.may_allow(x, z, (low + above, high + above))
    }
}
