//! What the weather asks of a provider of block behaviour.

use crate::world::ticks::{Reaction, TickRandom};

use super::{BlockView, Pos};

/// What the sky drops on a block.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
// twin type: the SDK has its own, which guest code builds without this crate's world types
pub enum Falls {
    /// Nothing: it is dry, or the biome has neither rain nor snow.
    #[default]
    Nothing,
    /// Rain.
    Rain,
    /// Snow.
    Snow,
}

/// The weather of the blocks of a provider. Every method has a default that does nothing.
pub trait Weathers {
    /// Whether rain falls on the block at a position.
    fn rains_at(&self, _view: &dyn BlockView, _pos: Pos) -> bool {
        false
    }

    /// What the sky drops on the block at a position now.
    fn falls_at(&self, _view: &dyn BlockView, _pos: Pos) -> Falls {
        Falls::Nothing
    }

    /// One weather tick of a column, at the first block above everything that
    /// blocks motion or holds a fluid: ice, snow and what rain fills.
    fn weather_tick(&self, _view: &dyn BlockView, _top: Pos, _random: &mut TickRandom) -> Reaction {
        Reaction::default()
    }
}
