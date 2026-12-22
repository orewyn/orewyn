//! What a generation point reads: terrain, heights, pools, and the biomes allowed.

use std::collections::BTreeSet;

use super::geom::Pos;
use super::heights::{FIRST_FREE, Heights};
use super::pool::Library;
use crate::worldgen::biome::BiomeFilter;
use crate::worldgen::terrain::TerrainGenerator;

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

impl Context<'_> {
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
        self.may_allow(x, z, (FIRST_FREE.0 + above, FIRST_FREE.1 + above))
    }
}
