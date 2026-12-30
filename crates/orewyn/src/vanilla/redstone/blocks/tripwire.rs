//! Tripwires and the line between two hooks.

mod line;

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::behaviour::TouchBox;

use self::line::Line;
use crate::vanilla::redstone::state::{Kind, Prop, Side};
use crate::vanilla::redstone::{Direction, Entities, Flags, Host, Redstone, TickPriority, offset};

/// The end of the search for the other hook: a line has at most 40 tripwires.
const REACH: usize = 42;
/// How often a pressed tripwire and a line that a tripwire changed look again.
const RECHECK: u32 = 10;

/// The height of the box that an entity has to reach into.
fn line_box(attached: bool) -> TouchBox {
    let (low, high) = if attached {
        (0.0625, 0.15625)
    } else {
        (0.0, 0.5)
    };
    TouchBox {
        min: [0.0, low, 0.0],
        max: [1.0, high, 1.0],
    }
}

/// Why a hook works out its line again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    /// A player placed the hook.
    Placed,
    /// Its scheduled tick.
    Ticked,
    /// The hook is gone.
    Removed,
    /// The tripwire this many blocks away is now the state given.
    Wire(usize, u32),
}

impl Redstone {
    fn connects_line(&self, state: u32, dir: Direction) -> Side {
        let i = self.table.info(state);
        let joins = match i.kind {
            Kind::TripwireHook => i.facing == dir.opposite(),
            kind => kind == Kind::Tripwire,
        };
        if joins { Side::Flat } else { Side::None }
    }

    pub(crate) fn tripwire_placement<H: Host>(&self, h: &H, pos: BlockPos, state: u32) -> u32 {
        Direction::HORIZONTAL.iter().fold(state, |state, &dir| {
            let side = self.connects_line(h.state(offset(pos, dir)), dir);
            self.table.with_side(state, dir, side)
        })
    }

    pub(crate) fn tripwire_shape<H: Host>(
        &self,
        h: &H,
        pos: BlockPos,
        state: u32,
        dir: Direction,
    ) -> u32 {
        if matches!(dir, Direction::Up | Direction::Down) {
            return state;
        }
        let side = self.connects_line(h.state(offset(pos, dir)), dir);
        self.table.with_side(state, dir, side)
    }

    /// Tells the hook at the western or northern end of the line of the tripwire at `pos`, which is
    /// now `wire`.
    pub(crate) fn update_line<H: Host>(&self, h: &mut H, pos: BlockPos, wire: u32) {
        for dir in [Direction::South, Direction::West] {
            let mut at = pos;
            for distance in 1..REACH {
                at = offset(at, dir);
                let state = h.state(at);
                let i = self.table.info(state);
                if i.kind == Kind::TripwireHook {
                    if i.facing == dir.opposite() {
                        self.calculate_line(h, at, state, Change::Wire(distance, wire));
                    }
                    break;
                }
                if i.kind != Kind::Tripwire {
                    break;
                }
            }
        }
    }

    /// A hook was removed.
    pub(crate) fn hook_removed<H: Host>(&self, h: &mut H, pos: BlockPos, old: u32) {
        let i = self.table.info(old);
        if i.attached || i.powered {
            self.calculate_line(h, pos, old, Change::Removed);
        }
        if i.powered {
            Self::notify_with(h, pos, i.facing.opposite(), i.block);
        }
    }

    /// Reads the line from the hook `state` at `pos` and sets both hooks and the tripwires between
    /// them.
    pub(crate) fn calculate_line<H: Host>(
        &self,
        h: &mut H,
        pos: BlockPos,
        state: u32,
        change: Change,
    ) {
        let i = self.table.info(state);
        let dir = i.facing;
        let removed = change == Change::Removed;
        let Line {
            receiver,
            wires,
            attached,
            powered,
        } = self.read_line(h, pos, state, change);
        let new = self.table.with_bool(state, Prop::Attached, attached);
        let new = self.table.with_bool(new, Prop::Powered, powered);
        if receiver > 0 {
            let far = (0..receiver).fold(pos, |at, _| offset(at, dir));
            let facing = dir.opposite();
            let end = self.table.with_facing(new, facing);
            h.set_state(far, end, Flags::ALL);
            Self::notify_with(h, far, facing.opposite(), i.block);
            if self.table.info(h.state(pos)).kind != Kind::TripwireHook {
                self.hook_removed(h, pos, new);
                return;
            }
        }
        if !removed {
            h.set_state(pos, new, Flags::ALL);
            if change != Change::Placed {
                Self::notify_with(h, pos, dir.opposite(), i.block);
            }
        }
        if i.attached != attached {
            self.attach_wires(h, pos, dir, wires.iter().take(receiver), attached);
        }
    }

    /// Reads the entities on the tripwire and applies the change.
    fn check_tripwire<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let state = h.state(pos);
        let i = self.table.info(state);
        let down = h.entity_count(pos, line_box(i.attached), Entities::All) > 0;
        if down != i.powered {
            let new = self.table.with_bool(state, Prop::Powered, down);
            h.set_state(pos, new, Flags::ALL);
            self.update_line(h, pos, new);
        }
        if down {
            h.schedule_tick(pos, i.block, RECHECK, TickPriority::Normal);
        } else if i.powered {
            h.schedule_tick(pos, i.block, 1, TickPriority::Normal);
        }
    }

    pub(crate) fn tripwire_tick<H: Host>(&self, h: &mut H, pos: BlockPos) {
        if self.table.info(h.state(pos)).powered {
            self.check_tripwire(h, pos);
        }
    }

    pub(crate) fn tripwire_entered<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        if !i.powered && !h.has_scheduled_tick(pos, i.block) {
            self.check_tripwire(h, pos);
        }
    }
}
