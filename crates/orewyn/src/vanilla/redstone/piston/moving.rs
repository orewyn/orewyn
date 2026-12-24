//! The ticks of a moving block (`PistonMovingBlockEntity`).

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::{Flags, Host, Kind, Moving, Redstone};

impl Redstone {
    /// The tick of the moving block at `pos`: half a block further, or the end.
    pub fn tick_moving<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let Some(mut moving) = h.moving(pos) else {
            return;
        };
        moving.ticked = h.game_time();
        moving.previous = moving.progress;
        if moving.previous >= 1.0 {
            self.arrive(h, pos, &moving);
            return;
        }
        let progress = moving.progress + 0.5;
        h.set_moving(pos, moving);
        h.push_entities(pos, &moving, progress);
        moving.progress = progress.min(1.0);
        // An entity that was pushed onto a plate may have stopped the block.
        if h.moving(pos).is_some() {
            h.set_moving(pos, moving);
        }
    }

    fn is_moving<H: Host>(&self, h: &H, pos: BlockPos) -> bool {
        self.table.info(h.state(pos)).kind == Kind::MovingPiston
    }

    /// The block is in its new place.
    fn arrive<H: Host>(&self, h: &mut H, pos: BlockPos, moving: &Moving) {
        h.remove_moving(pos);
        if !self.is_moving(h, pos) {
            return;
        }
        let new = h.shaped(pos, moving.state);
        if new == self.air {
            h.set_state(pos, moving.state, Flags::new(340));
            if moving.state != self.air {
                h.destroy(pos);
            }
        } else {
            let new = h.dried(new);
            h.set_state(pos, new, Flags::new(67));
            h.neighbor_changed(pos, self.block_of(new));
        }
    }

    /// `finalTick`: the block lands at once; the arm of a piston that contracts vanishes.
    pub(super) fn final_tick<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let Some(moving) = h.moving(pos) else {
            return;
        };
        if moving.previous >= 1.0 {
            return;
        }
        h.remove_moving(pos);
        if self.is_moving(h, pos) {
            let new = if moving.source {
                self.air
            } else {
                h.shaped(pos, moving.state)
            };
            h.set_state(pos, new, Flags::ALL);
            h.neighbor_changed(pos, self.block_of(new));
        }
    }
}
