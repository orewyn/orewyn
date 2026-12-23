//! Blocks that fall.

use crate::tick::State;

impl State {
    /// Turns the blocks that a reaction names into falling entities.
    ///
    /// `ponytail:` there is no falling entity yet, so they stay. Upgrade path: the falling
    /// blocks of 0.2.3 replace this body.
    pub(crate) fn start_falls(&mut self) {
        self.blocks.falls.clear();
    }
}
