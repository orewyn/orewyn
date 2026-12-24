//! The lectern, which a page turn powers for a moment (`LecternBlock`).

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::{Kind, Prop};
use crate::vanilla::redstone::{BlockId, Direction, Flags, Host, Redstone, TickPriority, offset};

/// How long a turned page gives power.
const PULSE_TICKS: u32 = 2;

impl Redstone {
    /// Around the block that it stands on, which it powers.
    pub(crate) fn notify_under<H: Host>(h: &mut H, pos: BlockPos, block: BlockId) {
        h.update_neighbors(offset(pos, Direction::Down), block);
    }

    /// A player turned a page of the book at `pos`.
    pub(crate) fn turn_page<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let state = h.state(pos);
        let i = self.table.info(state);
        if i.kind != Kind::Lectern {
            return;
        }
        let new = self.table.with_bool(state, Prop::Powered, true);
        h.set_state(pos, new, Flags::ALL);
        Self::notify_under(h, pos, i.block);
        h.schedule_tick(pos, i.block, PULSE_TICKS, TickPriority::Normal);
    }

    pub(crate) fn lectern_tick<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let new = self.table.with_bool(state, Prop::Powered, false);
        h.set_state(pos, new, Flags::ALL);
        Self::notify_under(h, pos, self.table.info(state).block);
    }
}
