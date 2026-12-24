//! Observers: a pulse out of the back when the block that they face changes its shape.

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::{Info, Prop};
use crate::vanilla::redstone::{Direction, Flags, Host, Redstone, TickPriority, offset};

/// The delay of the pulse, and its length, in ticks.
const PULSE: u32 = 2;

impl Redstone {
    /// A shape update from `dir` starts a pulse, if the observer faces that way.
    pub(crate) fn observer_saw<H: Host>(h: &mut H, pos: BlockPos, i: &Info, dir: Direction) {
        if i.facing == dir && !i.powered && !h.has_scheduled_tick(pos, i.block) {
            h.schedule_tick(pos, i.block, PULSE, TickPriority::Normal);
        }
    }

    pub(crate) fn observer_tick<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        let next = self.table.with_bool(state, Prop::Powered, !i.powered);
        h.set_state(pos, next, Flags::SHAPES);
        if !i.powered {
            h.schedule_tick(pos, i.block, PULSE, TickPriority::Normal);
        }
        Self::notify_behind(h, pos, &i);
    }

    /// An observer that is placed powered, with no tick to turn it off, turns off at once.
    pub(crate) fn observer_placed<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        if i.powered && !h.has_scheduled_tick(pos, i.block) {
            let off = self.table.with_bool(state, Prop::Powered, false);
            // ponytail: vanilla sends no shape updates here. Upgrade path: a flag for that.
            h.set_state(pos, off, Flags::SHAPES);
            Self::notify_behind(h, pos, &i);
        }
    }

    /// Tells the block behind the observer, and the blocks around that one.
    pub(crate) fn notify_behind<H: Host>(h: &mut H, pos: BlockPos, i: &Info) {
        let behind = offset(pos, i.facing.opposite());
        h.neighbor_changed(behind, i.block);
        h.update_neighbors_except(behind, i.block, i.facing);
    }
}
