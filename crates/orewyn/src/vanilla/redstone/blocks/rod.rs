//! The lightning rod, which a strike powers for a moment.

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::{Info, Kind, Prop};
use crate::vanilla::redstone::{Flags, Host, Redstone, TickPriority};

/// How long a struck rod gives power.
const ACTIVATION_TICKS: u32 = 8;

impl Redstone {
    /// Lightning struck the block at `pos`, if it is a rod.
    pub(crate) fn strike_rod<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let state = h.state(pos);
        let i = self.table.info(state);
        if i.kind != Kind::LightningRod {
            return;
        }
        let new = self.table.with_bool(state, Prop::Powered, true);
        h.set_state(pos, new, Flags::ALL);
        Self::notify_with(h, pos, i.facing.opposite(), i.block);
        h.schedule_tick(pos, i.block, ACTIVATION_TICKS, TickPriority::Normal);
    }

    pub(crate) fn rod_placed<H: Host>(h: &mut H, pos: BlockPos, i: &Info) {
        if !h.has_scheduled_tick(pos, i.block) {
            h.schedule_tick(pos, i.block, ACTIVATION_TICKS, TickPriority::Normal);
        }
    }

    pub(crate) fn rod_tick<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let new = self.table.with_bool(state, Prop::Powered, false);
        h.set_state(pos, new, Flags::ALL);
        let i = self.table.info(state);
        Self::notify_with(h, pos, i.facing.opposite(), i.block);
    }
}
