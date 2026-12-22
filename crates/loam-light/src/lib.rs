//! `vanilla:lighting`: initial sky and block light for a chunk, with vanilla's propagation rules.
//!
//! The rules are those of the vanilla light engine: a block that emits light is a source; each
//! step into a cell takes away `max(1, dampening)`; the facing shapes of two states can close
//! the gap between them; sky light is 15 in every column above its lowest source and spreads
//! from there. The engine lights a chunk once, with its 3 by 3 neighbours, on bit masks: one
//! bit for each block, so that most of the work is 64 blocks at a time. `ponytail:` no updates
//! after a block change. Upgrade path: the update queue of 0.2.1 on the same grid.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod bits;
mod grid;
mod output;
mod props;
mod sky;
mod spread;

use std::sync::Arc;

use loam_world::provider::{Lighting, NeighbourRef, WorldCtx};
use loam_world::{Chunk, ChunkLight, SectionLight};

pub use props::{DIRECTIONS, LightProps, Mask, StateLight};

use grid::Grid;
use spread::Spread;

/// The first-party lighting provider.
#[derive(Debug, Clone)]
pub struct VanillaLighting {
    props: Arc<LightProps>,
}

impl VanillaLighting {
    /// A provider that uses these light properties.
    #[must_use]
    pub fn new(props: Arc<LightProps>) -> Self {
        Self { props }
    }

    /// Lights `chunk` with the neighbours that are given. A neighbour that is missing counts as
    /// a wall: light neither comes from it nor goes into it.
    ///
    /// # Errors
    ///
    /// Returns a message if a neighbour does not fit the chunk.
    pub fn light_chunk(
        &self,
        chunk: &Chunk,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<ChunkLight, String> {
        let grid = Grid::build(&self.props, chunk, neighbours)?;
        // A dimension without sky light has none, as in vanilla.
        let sky = if chunk.dimension.sky_light {
            let mut sky = Spread::new(&grid);
            sky.flood(&sky::open_cells(&grid));
            output::layer(&grid, &sky.run(), 15)
        } else {
            vec![SectionLight::Uniform(0); grid.sections + 2]
        };
        let block = if grid.emitters.is_empty() {
            vec![SectionLight::Uniform(0); grid.sections + 2]
        } else {
            let mut block = Spread::new(&grid);
            for e in &grid.emitters {
                block.source(e.cell, e.level);
            }
            output::layer(&grid, &block.run(), 0)
        };
        Ok(ChunkLight { sky, block })
    }
}

impl Lighting for VanillaLighting {
    fn light(
        &self,
        _world: &WorldCtx,
        chunk: &Chunk,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<ChunkLight, String> {
        self.light_chunk(chunk, neighbours)
    }
}
