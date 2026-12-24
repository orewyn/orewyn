//! Which sides of a dust connect, and the shape updates that keep them right.

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::signal::Wires;
use crate::vanilla::redstone::state::{Kind, Side};
use crate::vanilla::redstone::{Direction, Flags, Host, Redstone, Support, offset};

impl Redstone {
    fn connects(&self, state: u32, dir: Option<Direction>) -> bool {
        self.table.info(state).connects_wire(dir)
    }

    fn can_hold_wire<H: Host>(&self, h: &H, pos: BlockPos) -> bool {
        h.is_face_sturdy(pos, Direction::Up, Support::Full)
            || self.table.info(h.state(pos)).kind == Kind::Hopper
    }

    /// Whether dust survives at `pos`.
    pub(crate) fn wire_survives<H: Host>(&self, h: &H, pos: BlockPos) -> bool {
        self.can_hold_wire(h, offset(pos, Direction::Down))
    }

    fn connecting_side<H: Host>(
        &self,
        h: &H,
        pos: BlockPos,
        dir: Direction,
        above_free: bool,
    ) -> Side {
        let beside = offset(pos, dir);
        let state = h.state(beside);
        let trapdoor = matches!(self.table.info(state).kind, Kind::Trapdoor { .. });
        if above_free
            && (trapdoor || self.can_hold_wire(h, beside))
            && self.connects(h.state(offset(beside, Direction::Up)), None)
        {
            return if h.is_face_sturdy(beside, dir.opposite(), Support::Full) {
                Side::Up
            } else {
                Side::Flat
            };
        }
        let below = h.state(offset(beside, Direction::Down));
        if self.connects(state, Some(dir))
            || (!h.is_conductor(beside, state) && self.connects(below, None))
        {
            Side::Flat
        } else {
            Side::None
        }
    }

    fn above_free<H: Host>(h: &H, pos: BlockPos) -> bool {
        let above = offset(pos, Direction::Up);
        !h.is_conductor(above, h.state(above))
    }

    /// The dust state with all four sides connected, keeping the power.
    pub(crate) fn cross(&self, state: u32) -> u32 {
        Direction::HORIZONTAL
            .iter()
            .fold(state, |s, &d| self.table.with_side(s, d, Side::Flat))
    }

    fn dot(&self, state: u32) -> u32 {
        Direction::HORIZONTAL
            .iter()
            .fold(state, |s, &d| self.table.with_side(s, d, Side::None))
    }

    fn is_dot(&self, state: u32) -> bool {
        self.table
            .info(state)
            .sides
            .iter()
            .all(|&s| s == Side::None)
    }

    fn is_cross(&self, state: u32) -> bool {
        self.table
            .info(state)
            .sides
            .iter()
            .all(|&s| s != Side::None)
    }

    /// The state that dust takes with these sides at `pos` (`getConnectionState`).
    pub(crate) fn connection_state<H: Host>(&self, h: &H, state: u32, pos: BlockPos) -> u32 {
        let was_dot = self.is_dot(state);
        let free = Self::above_free(h, pos);
        let mut new = self.dot(state);
        for dir in Direction::HORIZONTAL {
            let side = self.connecting_side(h, pos, dir, free);
            new = self.table.with_side(new, dir, side);
        }
        if was_dot && self.is_dot(new) {
            return new;
        }
        let i = self.table.info(new);
        let on = |d| i.side(d) != Side::None;
        let along_x = on(Direction::East) || on(Direction::West);
        let along_z = on(Direction::North) || on(Direction::South);
        // A line with one end, or none, runs both ways.
        let fill = [
            (Direction::West, !on(Direction::West) && !along_z),
            (Direction::East, !on(Direction::East) && !along_z),
            (Direction::North, !on(Direction::North) && !along_x),
            (Direction::South, !on(Direction::South) && !along_x),
        ];
        for (dir, add) in fill {
            if add {
                new = self.table.with_side(new, dir, Side::Flat);
            }
        }
        new
    }

    /// The signal that dust gives towards `dir`.
    pub(crate) fn wire_signal<H: Host>(
        &self,
        h: &H,
        pos: BlockPos,
        state: u32,
        dir: Direction,
        wires: Wires,
    ) -> u8 {
        let power = self.table.info(state).power;
        if wires == Wires::Silent || dir == Direction::Down || power == 0 {
            return 0;
        }
        if dir == Direction::Up {
            return power;
        }
        let shape = self.table.info(self.connection_state(h, state, pos));
        if shape.side(dir.opposite()) == Side::None {
            0
        } else {
            power
        }
    }

    /// The shape update of dust.
    pub(crate) fn wire_shape<H: Host>(
        &self,
        h: &H,
        pos: BlockPos,
        state: u32,
        dir: Direction,
    ) -> u32 {
        match dir {
            Direction::Down if self.wire_survives(h, pos) => state,
            Direction::Down => self.air,
            Direction::Up => self.connection_state(h, state, pos),
            _ => {
                let side = self.connecting_side(h, pos, dir, Self::above_free(h, pos));
                let now = self.table.info(state).side(dir);
                let kept = (side == Side::None) == (now == Side::None) && !self.is_cross(state);
                if kept {
                    self.table.with_side(state, dir, side)
                } else {
                    let cross = self.table.with_side(self.cross(state), dir, side);
                    self.connection_state(h, cross, pos)
                }
            }
        }
    }

    /// Shape updates to dust one step up or down from a connected side.
    pub(crate) fn wire_indirect<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        for dir in Direction::HORIZONTAL {
            let beside = offset(pos, dir);
            if i.side(dir) == Side::None || self.table.info(h.state(beside)).kind == Kind::Wire {
                continue;
            }
            for step in [Direction::Down, Direction::Up] {
                let diagonal = offset(beside, step);
                if self.table.info(h.state(diagonal)).kind == Kind::Wire {
                    let from = offset(diagonal, dir.opposite());
                    h.shape_update(diagonal, dir.opposite(), from);
                }
            }
        }
    }

    /// A player switches a lone dust between a dot and a cross.
    pub(crate) fn toggle_wire<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) -> bool {
        if !self.is_cross(state) && !self.is_dot(state) {
            return false;
        }
        let other = if self.is_cross(state) {
            self.dot(state)
        } else {
            self.cross(state)
        };
        let new = self.connection_state(h, other, pos);
        if new == state {
            return false;
        }
        h.set_state(pos, new, Flags::NeighborsAndShapes);
        let (before, after) = (self.table.info(state), self.table.info(new));
        for dir in Direction::HORIZONTAL {
            let beside = offset(pos, dir);
            let changed = (before.side(dir) == Side::None) != (after.side(dir) == Side::None);
            if changed && h.is_conductor(beside, h.state(beside)) {
                h.update_neighbors_except(beside, after.block, dir.opposite());
            }
        }
        true
    }
}
