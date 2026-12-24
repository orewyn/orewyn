//! Telling comparators that what they read changed.

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::behaviour::BlockLevel;

use super::RedstoneLive;
use super::host::side_of;
use crate::vanilla::redstone::{BlockId, Direction, offset};

impl RedstoneLive {
    /// `updateNeighbourForOutputSignal`: tells the comparators that read `pos`.
    pub(super) fn tell_comparators(
        &self,
        level: &mut dyn BlockLevel,
        pos: BlockPos,
        source: BlockId,
    ) {
        for dir in Direction::HORIZONTAL {
            let mut near = offset(pos, dir);
            let state = level.state(side_of(near)).unwrap_or(self.engine.air);
            if self.shape(state).conductor {
                near = offset(near, dir);
            }
            let at = side_of(near);
            if level
                .state(at)
                .is_some_and(|s| self.engine.is_comparator(s))
            {
                level.notify(at, source.0);
            }
        }
    }
}
