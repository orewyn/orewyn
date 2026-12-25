//! What blocks build of themselves, such as golems.

use crate::world::ticks::Reaction;

use super::{BlockView, Pos};

/// Part of [`super::BlockBehaviour`].
pub trait Builds {
    /// What the head `head` builds at `pos`, as vanilla's carved pumpkins and wither skeleton
    /// skulls do: the blocks that go and the mob that appears. The head is at `pos` when a
    /// player placed it, and not yet when a dispenser is about to. `None` where nothing
    /// happens.
    fn build(&self, _view: &dyn BlockView, _pos: Pos, _head: u32) -> Option<Reaction> {
        None
    }
}
