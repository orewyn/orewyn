//! The lightning rod, which a strike powers for a moment (`LightningRodBlock`).

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::{Info, Kind, Prop};
use crate::vanilla::redstone::{Flags, Host, Redstone, TickPriority, offset};

/// How long a struck rod gives power.
const ACTIVATION_TICKS: u32 = 8;

impl Redstone {
    /// Around the rod and around the block it stands on.
    pub(crate) fn notify_rod<H: Host>(h: &mut H, pos: BlockPos, i: &Info) {
        h.update_neighbors(pos, i.block);
        h.update_neighbors(offset(pos, i.facing.opposite()), i.block);
    }

    /// Lightning struck the block at `pos`, if it is a rod.
    pub(crate) fn strike_rod<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let state = h.state(pos);
        let i = self.table.info(state);
        if i.kind != Kind::LightningRod {
            return;
        }
        let new = self.table.with_bool(state, Prop::Powered, true);
        h.set_state(pos, new, Flags::ALL);
        Self::notify_rod(h, pos, &i);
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
        Self::notify_rod(h, pos, &self.table.info(state));
    }
}
