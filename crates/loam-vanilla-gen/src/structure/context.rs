//! What a generation point reads: terrain, heights, pools, and the biomes allowed.

use std::collections::BTreeSet;

use super::geom::Pos;
use super::heights::Heights;
use super::pool::Library;
use crate::terrain::TerrainGenerator;

/// `Structure.GenerationContext`, for one structure.
pub(crate) struct Context<'a> {
    pub(crate) terrain: &'a TerrainGenerator,
    pub(crate) heights: &'a Heights,
    pub(crate) library: &'a Library,
    pub(crate) biomes: &'a BTreeSet<String>,
}

impl Context<'_> {
    /// Whether the biome at block `pos` is one of the structure's (`isValidBiome`).
    pub(crate) fn biome_allows(&self, pos: Pos) -> bool {
        let biome = self
            .terrain
            .biome_at_quart(pos[0] >> 2, pos[1] >> 2, pos[2] >> 2);
        self.biomes.contains(&*biome)
    }
}
