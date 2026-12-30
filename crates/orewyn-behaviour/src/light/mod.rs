//! `vanilla:lighting`: initial sky and block light for a chunk, with vanilla's propagation rules.
//!
//! The rules are those of the vanilla light engine: a block that emits light is a source; each
//! step into a cell takes away `max(1, dampening)`; the facing shapes of two states can close
//! the gap between them; sky light is 15 in every column above its lowest source and spreads
//! from there, in a dimension that has sky light. The engine lights a chunk once, with its
//! 3 by 3 neighbours, on bit masks: one bit for each block, so that most of the work is 64
//! blocks at a time, and only in the band of heights that light can reach. A block change
//! updates the stored light with vanilla's decrease and increase queues.

mod bits;
mod grid;
mod output;
mod props;
mod reach;
mod scratch;
mod sky;
mod spread;
mod update;

use std::sync::Arc;

use crate::model::lighting::Lighting;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx};
use orewyn_shared::world::{Chunk, ChunkLight, LightSection, SectionLight};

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
        let mut grid = Grid::build(&self.props, chunk, neighbours)?;
        // A dimension without sky light (the Nether) gets an all-zero sky layer, which counts
        // as lit, so the chunk is not lit again and nothing is sent or saved for it.
        let sky = if chunk.dimension.sky_light {
            sky_layer(&mut grid)
        } else {
            output::layer(&grid, None, 0)
        };
        let block = block_layer(&mut grid);
        Ok(ChunkLight { sky, block })
    }
}

/// How far light goes at most: it starts at 15 and loses a level with each step.
const REACH: usize = 14;

/// Sky light. It spreads from the lowest `y` where the whole grid sees the sky, to as far
/// below the lowest open cell as light goes: above that band all is 15, below it all is dark.
fn sky_layer(grid: &mut Grid<'_>) -> Vec<SectionLight> {
    let open = sky::open_cells(grid);
    let Some(low) = open.low else {
        return output::layer(grid, None, 15);
    };
    // The band ends with the chunk section of `full`, so that a section is one or the other.
    let top = (open.full.saturating_sub(1) / 16 + 1) * 16;
    let ys = low.saturating_sub(REACH).max(1)..=top.min(grid.top());
    grid.ensure(ys.clone());
    let mut sky = Spread::new(grid, ys);
    sky.flood(&open.cells, open.full);
    output::layer(grid, Some(&sky.run()), 15)
}

/// Block light, in the band of `y` that the light of the emitters can reach.
fn block_layer(grid: &mut Grid<'_>) -> Vec<SectionLight> {
    let emitters = grid.emitters();
    let reach = |e: &grid::Emitter| (e.cell as usize / 64 / grid::WIDTH, usize::from(e.level));
    let low = emitters.iter().map(reach).map(|(y, l)| y.saturating_sub(l));
    let high = emitters.iter().map(reach).map(|(y, l)| y + l);
    let (Some(low), Some(high)) = (low.min(), high.max()) else {
        return output::layer(grid, None, 0);
    };
    let ys = low.max(1)..=high.min(grid.top());
    grid.ensure(ys.clone());
    let mut block = Spread::new(grid, ys);
    for e in &emitters {
        block.source(e.cell, e.level);
    }
    output::layer(grid, Some(&block.run()), 0)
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

    fn update(&self, chunks: &[&Chunk], changed: &[Pos]) -> Vec<LightSection> {
        update::update(&self.props, chunks, changed)
    }

    fn changes_light(&self, old: u32, new: u32) -> bool {
        self.props.class(old) != self.props.class(new)
    }

    fn only_dims_falling_light(&self, old: u32, new: u32) -> bool {
        let of = |state| self.props.get(self.props.class(state));
        let (old, new) = (of(old), of(new));
        // Light that spreads loses a level at each step with a dampening of 0 as with 1.
        old.emission == new.emission
            && old.faces == new.faces
            && old.dampening.max(new.dampening) <= 1
    }

    fn dampening(&self, state: u32) -> u8 {
        self.props.get(self.props.class(state)).dampening
    }
}
