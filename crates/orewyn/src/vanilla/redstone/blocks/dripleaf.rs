//! Big dripleaves, which tilt under what stands on them and when a projectile hits them, and
//! come back up after a while or at once with a signal (`BigDripleafBlock`).

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::behaviour::TouchBox;

use crate::vanilla::redstone::{Entities, Flags, Host, Noise, Redstone, TickPriority};

/// Where an entity on the ground weighs a leaf down.
const LEAF_TOP: TouchBox = TouchBox {
    min: [0.0, 0.6875, 0.0],
    max: [1.0, 1.0, 1.0],
};

// The values of `tilt`, as indices of `state::TILT`.
const NONE: u8 = 0;
const UNSTABLE: u8 = 1;
const PARTIAL: u8 = 2;
const FULL: u8 = 3;

impl Redstone {
    /// `entityInside`: a level leaf starts to give way, unless a signal holds it.
    pub(crate) fn dripleaf_entered<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        if self.table.info(state).tilt == NONE
            && h.entity_count(pos, LEAF_TOP, Entities::Standing) > 0
            && !self.has_neighbor_signal(h, pos)
        {
            self.tilt(h, pos, state, UNSTABLE);
        }
    }

    /// `onProjectileHit`: the leaf tilts all the way at once.
    pub(crate) fn dripleaf_hit<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        h.noise(pos, Noise::Tilt { up: false });
        self.tilt(h, pos, state, FULL);
    }

    /// The next step of a tilted leaf.
    pub(crate) fn dripleaf_tick<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let tilt = self.table.info(state).tilt;
        if self.has_neighbor_signal(h, pos) || tilt == FULL {
            self.level_out(h, pos, state);
        } else if tilt == UNSTABLE {
            h.noise(pos, Noise::Tilt { up: false });
            self.tilt(h, pos, state, PARTIAL);
        } else if tilt == PARTIAL {
            h.noise(pos, Noise::Tilt { up: false });
            self.tilt(h, pos, state, FULL);
        }
    }

    pub(crate) fn dripleaf_neighbor_changed<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        if self.has_neighbor_signal(h, pos) {
            self.level_out(h, pos, state);
        }
    }

    /// Sets the tilt and waits for the next step. A tick that already waits stays as it is.
    fn tilt<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32, tilt: u8) {
        h.set_state(pos, self.table.with_tilt(state, tilt), Flags::SHAPES);
        let delay = if tilt == FULL { 100 } else { 10 };
        let block = self.table.info(state).block;
        h.schedule_tick(pos, block, delay, TickPriority::Normal);
    }

    fn level_out<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        if self.table.info(state).tilt != NONE {
            h.set_state(pos, self.table.with_tilt(state, NONE), Flags::SHAPES);
            h.noise(pos, Noise::Tilt { up: true });
        }
    }
}
