//! The box of an entity, as blocks that entities matter to see it.

use orewyn_shared::world::behaviour::{Pos, TouchBox};

/// An entity that reaches into a block.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Toucher {
    /// The corners of its box in the world.
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub living: bool,
    pub minecart: bool,
    /// The comparator signal of a minecart with slots.
    pub signal: Option<u8>,
}

impl Toucher {
    /// Whether it reaches into `area` of the block at `pos`; a touching face does not.
    pub(crate) fn reaches(&self, pos: Pos, area: TouchBox) -> bool {
        (0..3).all(|i| {
            let block = f64::from(pos[i]);
            self.min[i] < block + area.max[i] && self.max[i] > block + area.min[i]
        })
    }
}
