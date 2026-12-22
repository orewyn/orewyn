//! `vanilla:lighting`: initial sky and block light for a chunk, with vanilla's propagation rules.
//!
//! The rules are those of the vanilla light engine: a block that emits light is a source; each
//! step into a cell takes away `max(1, dampening)`; the facing shapes of two states can close
//! the gap between them; sky light is 15 in every column above its lowest source and spreads
//! from there, in a dimension that has sky light. The engine lights a chunk from its 3 by 3 neighbours, and the kernel lights the
//! chunks around a changed block again.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod grid;
mod output;
mod props;
mod sky;
mod spread;

use std::sync::Arc;

use loam_world::provider::{Lighting, NeighbourRef, WorldCtx};
use loam_world::{Chunk, ChunkLight};

pub use grid::Grid;
pub use props::{DIRECTIONS, LightProps, Mask, StateLight};

use spread::Queue;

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
        let props = &*self.props;
        let grid = Grid::build(props, chunk, neighbours)?;
        let mut queue = Queue::new();
        // A dimension without sky light (the Nether) gets an all-zero sky layer, which counts
        // as lit, so the chunk is not lit again and nothing is sent or saved for it.
        let sky = chunk.dimension.sky_light.then(|| {
            let mut sky = vec![0u8; grid.classes.len()];
            sky::seed(props, &grid, &mut sky, &mut queue);
            spread::spread(props, &grid, &mut sky, &mut queue);
            sky
        });

        let mut block = vec![0u8; grid.classes.len()];
        for (cell, class) in grid.classes.iter().enumerate() {
            let emission = props.get(*class).emission;
            if emission > 0 {
                block[cell] = emission;
                queue.push(emission, cell);
            }
        }
        spread::spread(props, &grid, &mut block, &mut queue);
        Ok(output::chunk_light(&grid, sky.as_deref(), &block))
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

    fn changes_light(&self, old: u32, new: u32) -> bool {
        self.props.class(old) != self.props.class(new)
    }
}
