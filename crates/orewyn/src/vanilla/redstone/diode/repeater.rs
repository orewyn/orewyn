//! Repeaters: delay, locking and pulse extension.

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::{Info, Prop};
use crate::vanilla::redstone::{Direction, Flags, Host, Redstone, TickPriority};

impl Redstone {
    pub(crate) fn is_locked<H: Host>(&self, h: &H, pos: BlockPos, i: &Info) -> bool {
        self.side_inputs(h, pos, i) > 0
    }

    pub(crate) fn check_repeater<H: Host>(&self, h: &mut H, pos: BlockPos, i: &Info) {
        if self.is_locked(h, pos, i)
            || i.powered == self.should_turn_on(h, pos, i)
            || h.will_tick_this_tick(pos, i.block)
        {
            return;
        }
        let priority = if self.prioritized(h, pos, i) {
            TickPriority::ExtremelyHigh
        } else if i.powered {
            TickPriority::VeryHigh
        } else {
            TickPriority::High
        };
        h.schedule_tick(pos, i.block, delay(i), priority);
    }

    pub(crate) fn repeater_tick<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        if self.is_locked(h, pos, &i) {
            return;
        }
        let on = self.should_turn_on(h, pos, &i);
        if i.powered && !on {
            h.set_state(
                pos,
                self.table.with_bool(state, Prop::Powered, false),
                Flags::Shapes,
            );
        } else if !i.powered {
            // A pulse shorter than the delay still comes out, one delay long.
            h.set_state(
                pos,
                self.table.with_bool(state, Prop::Powered, true),
                Flags::Shapes,
            );
            if !on {
                h.schedule_tick(pos, i.block, delay(&i), TickPriority::VeryHigh);
            }
        }
    }

    pub(crate) fn repeater_shape<H: Host>(
        &self,
        h: &H,
        pos: BlockPos,
        state: u32,
        dir: Direction,
    ) -> u32 {
        let i = self.table.info(state);
        if dir.same_axis(i.facing) {
            return state;
        }
        let locked = self.is_locked(h, pos, &i);
        self.table.with_bool(state, Prop::Locked, locked)
    }

    pub(crate) fn cycle_repeater<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) -> bool {
        h.set_state(
            pos,
            self.table.cycle_delay(state),
            Flags::NeighborsAndShapes,
        );
        true
    }
}

/// The delay of a repeater in game ticks.
fn delay(i: &Info) -> u32 {
    u32::from(i.delay) * 2
}
