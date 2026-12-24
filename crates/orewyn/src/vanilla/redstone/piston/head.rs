//! The head of an extended piston (`PistonHeadBlock`).

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::Info;
use crate::vanilla::redstone::{BlockId, Direction, Flags, Host, Kind, Redstone, offset};

impl Redstone {
    /// Whether `base` is the extended piston of this head.
    fn fits(&self, head: &Info, base: u32) -> bool {
        let b = self.table.info(base);
        b.kind
            == Kind::Piston {
                sticky: head.sticky,
            }
            && b.extended
            && b.facing == head.facing
    }

    /// `canSurvive`: behind it is its base, or the arm that still moves.
    fn head_survives<H: Host>(&self, h: &H, pos: BlockPos, head: &Info) -> bool {
        let base = h.state(offset(pos, head.facing.opposite()));
        let b = self.table.info(base);
        self.fits(head, base) || (b.kind == Kind::MovingPiston && b.facing == head.facing)
    }

    /// The base of a head that a creative player breaks, which drops nothing.
    pub(crate) fn remove_base<H: Host>(&self, h: &mut H, pos: BlockPos, head: &Info) {
        let base = offset(pos, head.facing.opposite());
        if self.fits(head, h.state(base)) {
            h.set_state(base, self.air, Flags::ALL);
        }
    }

    pub(crate) fn head_removed<H: Host>(&self, h: &mut H, pos: BlockPos, head: &Info) {
        let base = offset(pos, head.facing.opposite());
        if self.fits(head, h.state(base)) {
            h.destroy(base);
        }
    }

    pub(crate) fn head_neighbor_changed<H: Host>(
        &self,
        h: &mut H,
        pos: BlockPos,
        head: &Info,
        source: BlockId,
    ) {
        if self.head_survives(h, pos, head) {
            h.neighbor_changed(offset(pos, head.facing.opposite()), source);
        }
    }

    pub(crate) fn head_shape<H: Host>(
        &self,
        h: &H,
        pos: BlockPos,
        state: u32,
        dir: Direction,
    ) -> u32 {
        let head = self.table.info(state);
        if dir.opposite() == head.facing && !self.head_survives(h, pos, &head) {
            self.air
        } else {
            state
        }
    }
}
