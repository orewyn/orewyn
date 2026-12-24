//! Comparators: compare, subtract and the signal of containers.

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::{Info, Kind, Prop};
use crate::vanilla::redstone::{Flags, Host, Redstone, TickPriority, offset};

/// The delay of a comparator in game ticks.
const DELAY: u32 = 2;

impl Redstone {
    /// The rear input, which a container or an item frame replaces.
    fn comparator_input<H: Host>(&self, h: &H, pos: BlockPos, i: &Info) -> u8 {
        let signal = self.rear_input(h, pos, i);
        let target = offset(pos, i.facing);
        let face = i.facing.opposite();
        if let Some(analog) = h.container_signal(target, face) {
            return analog;
        }
        if signal >= 15 || !h.is_conductor(target, h.state(target)) {
            return signal;
        }
        // A container or a frame one block further, behind a solid block.
        let behind = offset(target, i.facing);
        let frame = h.frame_signal(behind, i.facing);
        let container = h.container_signal(behind, face);
        frame.max(container).unwrap_or(signal)
    }

    fn comparator_value<H: Host>(&self, h: &H, pos: BlockPos, i: &Info) -> u8 {
        let input = self.comparator_input(h, pos, i);
        if input == 0 {
            return 0;
        }
        let side = self.side_inputs(h, pos, i);
        if side > input {
            0
        } else if i.subtract {
            input - side
        } else {
            input
        }
    }

    pub(crate) fn comparator_should_turn_on<H: Host>(
        &self,
        h: &H,
        pos: BlockPos,
        i: &Info,
    ) -> bool {
        let input = self.comparator_input(h, pos, i);
        if input == 0 {
            return false;
        }
        let side = self.side_inputs(h, pos, i);
        input > side || (input == side && !i.subtract)
    }

    pub(crate) fn check_comparator<H: Host>(&self, h: &mut H, pos: BlockPos, i: &Info) {
        if h.will_tick_this_tick(pos, i.block) {
            return;
        }
        let value = self.comparator_value(h, pos, i);
        if value != h.comparator_output(pos) || i.powered != self.should_turn_on(h, pos, i) {
            let priority = if self.prioritized(h, pos, i) {
                TickPriority::High
            } else {
                TickPriority::Normal
            };
            h.schedule_tick(pos, i.block, DELAY, priority);
        }
    }

    /// Stores the new output and, if it matters, switches and notifies.
    pub(crate) fn refresh_comparator<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        if i.kind != Kind::Comparator {
            return;
        }
        let value = self.comparator_value(h, pos, &i);
        let old = h.comparator_output(pos);
        h.set_comparator_output(pos, value);
        if old == value && i.subtract {
            return;
        }
        let on = self.should_turn_on(h, pos, &i);
        if i.powered != on {
            let new = self.table.with_bool(state, Prop::Powered, on);
            h.set_state(pos, new, Flags::Shapes);
        }
        Self::update_front(h, pos, &i);
    }

    pub(crate) fn toggle_comparator<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) -> bool {
        let new = self.table.toggle_mode(state);
        h.set_state(pos, new, Flags::Shapes);
        if self.table.info(h.state(pos)).block == self.table.info(new).block {
            self.refresh_comparator(h, pos, new);
        }
        true
    }
}
