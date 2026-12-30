//! What an enderman carries and how it looks when it is angry.

use super::NpcForm;

#[cfg(orewyn_worlds)]
use crate::blocks::BlockState;

impl NpcForm {
    /// The block that an `enderman` carries.
    #[cfg(orewyn_worlds)]
    #[must_use]
    pub fn carried_block(self, state: BlockState) -> Self {
        self.number("carried_block", state.0)
    }

    /// An `enderman` with its mouth open.
    #[must_use]
    pub fn angry(self) -> Self {
        self.flag("angry", true)
    }
}
