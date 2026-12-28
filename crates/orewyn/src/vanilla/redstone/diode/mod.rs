//! Repeaters and comparators: what they share.

mod comparator;
mod repeater;

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::signal::Wires;
use crate::vanilla::redstone::state::{Info, Kind};
use crate::vanilla::redstone::{Direction, Host, Redstone, Support, offset};

impl Redstone {
    /// The signal into the back of a diode.
    pub(crate) fn rear_input<H: Host>(&self, h: &H, pos: BlockPos, i: &Info) -> u8 {
        let target = offset(pos, i.facing);
        let signal = self.signal(h, target, i.facing, Wires::Signal);
        let t = self.table.info(h.state(target));
        let dust = if t.kind == Kind::Wire { t.power } else { 0 };
        signal.max(dust)
    }

    /// The stronger of the two side inputs. A repeater hears diodes only.
    pub(crate) fn side_inputs<H: Host>(&self, h: &H, pos: BlockPos, i: &Info) -> u8 {
        let diodes_only = i.kind == Kind::Repeater;
        let right = i.facing.clockwise();
        [right, right.opposite()]
            .into_iter()
            .map(|d| self.side_input(h, offset(pos, d), d, diodes_only))
            .max()
            .unwrap_or(0)
    }

    pub(crate) fn should_turn_on<H: Host>(&self, h: &H, pos: BlockPos, i: &Info) -> bool {
        if i.kind == Kind::Comparator {
            self.comparator_should_turn_on(h, pos, i)
        } else {
            self.rear_input(h, pos, i) > 0
        }
    }

    /// Whether the diode feeds the side of another diode, which makes its tick come first.
    pub(crate) fn prioritized<H: Host>(&self, h: &H, pos: BlockPos, i: &Info) -> bool {
        let back = i.facing.opposite();
        let ahead = self.table.info(h.state(offset(pos, back)));
        ahead.is_diode() && ahead.facing != back
    }

    /// Notifies the block that the output of a diode or observer feeds, then that block's other
    /// neighbours.
    pub(crate) fn update_front<H: Host>(h: &mut H, pos: BlockPos, i: &Info) {
        let front = offset(pos, i.facing.opposite());
        h.neighbor_changed(front, i.block);
        h.update_neighbors_except(front, i.block, i.facing);
    }

    pub(crate) fn diode_neighbor_changed<H: Host>(&self, h: &mut H, pos: BlockPos, i: &Info) {
        if h.is_face_sturdy(offset(pos, Direction::Down), Direction::Up, Support::Rigid) {
            if i.kind == Kind::Comparator {
                self.check_comparator(h, pos, i);
            } else {
                self.check_repeater(h, pos, i);
            }
        } else {
            h.destroy(pos);
            Self::notify_all(h, pos, i.block);
        }
    }
}
