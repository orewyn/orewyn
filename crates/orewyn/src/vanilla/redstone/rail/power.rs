//! Powered and activator rails, which pass a signal along eight rails.

use orewyn_shared::world::BlockPos;

use super::RailShape;
use crate::vanilla::redstone::state::{Info, Prop};
use crate::vanilla::redstone::{Direction, Flags, Host, Redstone, offset};

/// How far along the rails a signal reaches.
const REACH: u32 = 8;

/// The next rail along `shape` from `pos`: its position, whether a rail one below counts too,
/// and the axis it must run along.
fn along(pos: BlockPos, shape: RailShape, forward: bool) -> (BlockPos, bool, RailShape) {
    use Direction::{East, North, South, Up, West};
    let towards = match shape {
        RailShape::NorthSouth | RailShape::AscendingNorth | RailShape::AscendingSouth => {
            if forward { South } else { North }
        }
        _ => {
            if forward {
                West
            } else {
                East
            }
        }
    };
    let axis = match towards {
        North | South => RailShape::NorthSouth,
        _ => RailShape::EastWest,
    };
    let next = offset(pos, towards);
    if shape.ascends() == Some(towards) {
        (offset(next, Up), false, axis)
    } else {
        (next, true, axis)
    }
}

impl Redstone {
    /// `findPoweredRailSignal`: whether a powered rail of the same block leads from `pos` to
    /// one with a signal.
    fn finds_power<H: Host>(&self, h: &H, pos: BlockPos, forward: bool, depth: u32) -> bool {
        if depth >= REACH {
            return false;
        }
        let i = self.table.info(h.state(pos));
        let (next, or_below, axis) = along(pos, i.shape, forward);
        self.passes(h, next, &i, forward, depth, axis)
            || (or_below && self.passes(h, offset(next, Direction::Down), &i, forward, depth, axis))
    }

    fn passes<H: Host>(
        &self,
        h: &H,
        pos: BlockPos,
        from: &Info,
        forward: bool,
        depth: u32,
        axis: RailShape,
    ) -> bool {
        use RailShape::{
            AscendingEast, AscendingNorth, AscendingSouth, AscendingWest, EastWest, NorthSouth,
        };
        let i = self.table.info(h.state(pos));
        let crosses = match axis {
            EastWest => matches!(i.shape, NorthSouth | AscendingNorth | AscendingSouth),
            _ => matches!(i.shape, EastWest | AscendingEast | AscendingWest),
        };
        i.block == from.block
            && !crosses
            && i.powered
            && (self.has_neighbor_signal(h, pos) || self.finds_power(h, pos, forward, depth + 1))
    }

    /// `PoweredRailBlock.updateState`.
    pub(crate) fn update_powered_rail<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        let power = self.has_neighbor_signal(h, pos)
            || self.finds_power(h, pos, true, 0)
            || self.finds_power(h, pos, false, 0);
        if power == i.powered {
            return;
        }
        let new = self.table.with_bool(state, Prop::Powered, power);
        h.set_state(pos, new, Flags::NeighborsAndShapes);
        h.update_neighbors(offset(pos, Direction::Down), i.block);
        if i.shape.ascends().is_some() {
            h.update_neighbors(offset(pos, Direction::Up), i.block);
        }
    }
}
