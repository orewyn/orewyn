//! The four rails: shapes, support, power and the detector (`BaseRailBlock` and its classes).

mod connect;
mod power;
mod shape;

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::behaviour::TouchBox;

pub(crate) use shape::RailShape;

use crate::vanilla::redstone::state::{Info, Kind, Prop};
use crate::vanilla::redstone::{
    BlockId, Direction, Entities, Flags, Host, Redstone, Support, TickPriority, offset,
};

/// Where a minecart presses a detector rail (`getSearchBB`).
const DETECTOR: TouchBox = TouchBox {
    min: [0.2, 0.0, 0.2],
    max: [0.8, 0.8, 0.8],
};

/// How long a detector rail waits before it looks for a cart again.
const DETECTOR_TICKS: u32 = 20;

impl Redstone {
    /// `onPlace` of a rail that was not there before.
    pub(crate) fn rail_placed<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let powered = self.has_neighbor_signal(h, pos);
        let state = self.place_rail(h, pos, powered, true);
        let i = self.table.info(state);
        if i.kind != Kind::Rail {
            h.neighbor_changed(pos, i.block);
        }
        if i.kind == Kind::DetectorRail {
            self.check_detector(h, pos, state);
        }
    }

    /// Whether the rail lost the block below it, or the one that it climbs on.
    fn rail_unsupported<H: Host>(h: &H, pos: BlockPos, shape: RailShape) -> bool {
        let holds = |p| h.is_face_sturdy(p, Direction::Up, Support::Rigid);
        !holds(offset(pos, Direction::Down))
            || shape.ascends().is_some_and(|d| !holds(offset(pos, d)))
    }

    /// `neighborChanged` of a rail.
    pub(crate) fn rail_neighbor_changed<H: Host>(
        &self,
        h: &mut H,
        pos: BlockPos,
        state: u32,
        source: BlockId,
    ) {
        let i = self.table.info(state);
        if Self::rail_unsupported(h, pos, i.shape) {
            h.destroy(pos);
            return;
        }
        match i.kind {
            Kind::PoweredRail => self.update_powered_rail(h, pos, state),
            // A junction of three switches when a signal source next to it changes.
            Kind::Rail
                if self.table.kind_of(source).is_signal_source()
                    && self.potential_connections(h, pos) == 3 =>
            {
                let powered = self.has_neighbor_signal(h, pos);
                self.place_rail(h, pos, powered, false);
            }
            _ => {}
        }
    }

    /// `affectNeighborsAfterRemoval` of a rail.
    pub(crate) fn rail_removed<H: Host>(h: &mut H, pos: BlockPos, i: &Info) {
        if i.shape.ascends().is_some() {
            h.update_neighbors(offset(pos, Direction::Up), i.block);
        }
        if i.kind != Kind::Rail {
            h.update_neighbors(pos, i.block);
            h.update_neighbors(offset(pos, Direction::Down), i.block);
        }
    }

    /// `checkPressed` of a detector rail.
    fn check_detector<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        if !h.is_face_sturdy(offset(pos, Direction::Down), Direction::Up, Support::Rigid) {
            return;
        }
        let pressed = h.entity_count(pos, DETECTOR, Entities::Minecarts) > 0;
        if pressed != i.powered {
            let new = self.table.with_bool(state, Prop::Powered, pressed);
            h.set_state(pos, new, Flags::NeighborsAndShapes);
            for at in i.shape.connections(pos) {
                let block = self.block_of(h.state(at));
                h.neighbor_changed(at, block);
            }
            h.update_neighbors(pos, i.block);
            h.update_neighbors(offset(pos, Direction::Down), i.block);
        }
        if pressed {
            h.schedule_tick(pos, i.block, DETECTOR_TICKS, TickPriority::Normal);
        }
    }

    pub(crate) fn detector_tick<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        if self.table.info(state).powered {
            self.check_detector(h, pos, state);
        }
    }

    pub(crate) fn detector_entered<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        if !self.table.info(state).powered {
            self.check_detector(h, pos, state);
        }
    }
}
