//! Growth that something other than a tick or an item asks for, such as a plugin.

use crate::world::ticks::{Reaction, TickRandom};

use super::{BlockView, Pos};

/// What to do to the block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Growing {
    /// One dose of bone meal, with its chance to fail and its particles.
    BoneMeal,
    /// The whole tree of a sapling, propagule, azalea or mushroom at once.
    Tree,
}

/// Part of [`super::BlockBehaviour`].
pub trait Grows {
    /// What `how` does to the block at `pos`. `None` is where the block does not take it. A tree
    /// without room is an empty reaction.
    fn grow_now(
        &self,
        _view: &dyn BlockView,
        _pos: Pos,
        _how: Growing,
        _random: &mut TickRandom,
    ) -> Option<Reaction> {
        None
    }
}
