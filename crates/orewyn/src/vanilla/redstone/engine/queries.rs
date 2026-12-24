//! What the engine knows of a state without a host.

use super::Redstone;
use crate::vanilla::redstone::BlockId;
use crate::vanilla::redstone::state::Kind;

impl Redstone {
    /// The block of a state, which is what a scheduled tick and an update name.
    #[must_use]
    pub fn block_of(&self, state: u32) -> BlockId {
        self.table.info(state).block
    }

    /// Whether this engine gives the block of the state a behaviour.
    #[must_use]
    pub fn handles(&self, state: u32) -> bool {
        !matches!(
            self.table.info(state).kind,
            Kind::Other | Kind::Air | Kind::Slime | Kind::Honey
        )
    }

    /// Whether the state is a comparator, which reads the signals of the blocks next to it.
    pub(crate) fn is_comparator(&self, state: u32) -> bool {
        self.table.info(state).kind == Kind::Comparator
    }
}
