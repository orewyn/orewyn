//! What the kernel and the blocks ask about the power at a position.

use orewyn_shared::world::behaviour::{BlockLevel, Pos};

use super::RedstoneLive;
use super::host::block_pos;
use crate::vanilla::redstone::signal::Wires;

impl RedstoneLive {
    /// The strongest signal that a neighbour gives `pos` (`getBestNeighborSignal`).
    pub fn best_neighbor_signal(&self, level: &mut dyn BlockLevel, pos: Pos) -> u8 {
        self.engine
            .best_neighbor_signal(&self.host(level), block_pos(pos), Wires::Signal)
    }

    /// Whether `pos` is quasi-powered: it or the block above it has a signal.
    pub fn has_quasi_signal(&self, level: &mut dyn BlockLevel, pos: Pos) -> bool {
        self.engine
            .has_quasi_signal(&self.host(level), block_pos(pos))
    }
}
