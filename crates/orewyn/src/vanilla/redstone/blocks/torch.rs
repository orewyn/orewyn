//! Redstone torches and their burnout.

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::signal::Wires;
use crate::vanilla::redstone::state::{Info, Kind, Prop};
use crate::vanilla::redstone::{BlockId, Direction, Flags, Host, Redstone, TickPriority, offset};

/// The delay of a torch that changes, in ticks.
const DELAY: u32 = 2;
/// How long a burnt out torch waits before it tries again.
const BURNOUT: u32 = 160;

impl Redstone {
    /// Notifies the six neighbours of each neighbour of `pos`.
    pub(crate) fn notify_all<H: Host>(h: &mut H, pos: BlockPos, source: BlockId) {
        for dir in Direction::ALL {
            h.update_neighbors(offset(pos, dir), source);
        }
    }

    /// Notifies around `pos`, then around its neighbour in `dir`, such as its support.
    pub(crate) fn notify_with<H: Host>(h: &mut H, pos: BlockPos, dir: Direction, block: BlockId) {
        h.update_neighbors(pos, block);
        h.update_neighbors(offset(pos, dir), block);
    }

    /// Whether the block that holds the torch is powered.
    fn torch_powered<H: Host>(&self, h: &H, pos: BlockPos, i: &Info) -> bool {
        let dir = if i.kind == Kind::WallTorch {
            i.facing.opposite()
        } else {
            Direction::Down
        };
        self.signal(h, offset(pos, dir), dir, Wires::Signal) > 0
    }

    pub(crate) fn torch_neighbor_changed<H: Host>(&self, h: &mut H, pos: BlockPos, i: &Info) {
        if i.lit == self.torch_powered(h, pos, i) && !h.will_tick_this_tick(pos, i.block) {
            h.schedule_tick(pos, i.block, DELAY, TickPriority::Normal);
        }
    }

    pub(crate) fn torch_tick<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        let powered = self.torch_powered(h, pos, &i);
        let now = h.game_time();
        h.torch_toggles().expire(now);
        if i.lit && powered {
            let unlit = self.table.with_bool(state, Prop::Lit, false);
            h.set_state(pos, unlit, Flags::ALL);
            let toggles = h.torch_toggles();
            toggles.record(pos, now);
            if toggles.too_frequent(pos) {
                let block = self.table.info(h.state(pos)).block;
                h.schedule_tick(pos, block, BURNOUT, TickPriority::Normal);
            }
        } else if !i.lit && !powered && !h.torch_toggles().too_frequent(pos) {
            let lit = self.table.with_bool(state, Prop::Lit, true);
            h.set_state(pos, lit, Flags::ALL);
        }
    }
}
