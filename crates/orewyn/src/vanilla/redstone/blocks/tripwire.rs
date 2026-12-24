//! Tripwires, the line between two hooks, and targets.

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::behaviour::TouchBox;

use crate::vanilla::redstone::state::{Info, Kind, Prop, Side};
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

/// Why a hook works out its line again (the arguments of `calculateState`).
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

    /// Tells the hook at the western or northern end of the line of the tripwire at `pos`,
    /// which is now `wire` (`updateSource`).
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

    fn notify_hook<H: Host>(h: &mut H, pos: BlockPos, i: &Info, facing: Direction) {
        h.update_neighbors(pos, i.block);
        h.update_neighbors(offset(pos, facing.opposite()), i.block);
    }

    /// `affectNeighborsAfterRemoval` of a hook.
    pub(crate) fn hook_removed<H: Host>(&self, h: &mut H, pos: BlockPos, old: u32) {
        let i = self.table.info(old);
        if i.attached || i.powered {
            self.calculate_line(h, pos, old, Change::Removed);
        }
        if i.powered {
            Self::notify_hook(h, pos, &i, i.facing);
        }
    }

    /// `TripWireHookBlock.calculateState`: reads the line from the hook `state` at `pos` and
    /// sets both hooks and the tripwires between them.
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
        let mut attached = !removed;
        let mut powered = false;
        // The distance of the other hook, and the tripwires on the way.
        let mut receiver = 0;
        let mut wires = [None; REACH];
        let mut at = pos;
        for (distance, slot) in wires.iter_mut().enumerate().skip(1) {
            at = offset(at, dir);
            let here = h.state(at);
            let other = self.table.info(here);
            if other.kind == Kind::TripwireHook {
                if other.facing == dir.opposite() {
                    receiver = distance;
                }
                break;
            }
            let changed = match change {
                Change::Wire(source, wire) if source == distance => Some(wire),
                _ => None,
            };
            if other.kind != Kind::Tripwire && changed.is_none() {
                attached = false;
                continue;
            }
            let wire = changed.unwrap_or(here);
            let w = self.table.info(wire);
            powered |= !w.disarmed && w.powered;
            *slot = Some(wire);
            if changed.is_some() {
                h.schedule_tick(pos, i.block, RECHECK, TickPriority::Normal);
                attached &= !w.disarmed;
            }
        }
        attached &= receiver > 1;
        powered &= attached;
        let new = self.table.with_bool(state, Prop::Attached, attached);
        let new = self.table.with_bool(new, Prop::Powered, powered);
        if receiver > 0 {
            let far = (0..receiver).fold(pos, |at, _| offset(at, dir));
            let facing = dir.opposite();
            let end = self.table.with_facing(new, facing);
            h.set_state(far, end, Flags::NeighborsAndShapes);
            Self::notify_hook(h, far, &i, facing);
            if self.table.info(h.state(pos)).kind != Kind::TripwireHook {
                self.hook_removed(h, pos, new);
                return;
            }
        }
        if !removed {
            h.set_state(pos, new, Flags::NeighborsAndShapes);
            if change != Change::Placed {
                Self::notify_hook(h, pos, &i, dir);
            }
        }
        if i.attached != attached {
            let mut at = pos;
            for wire in wires.iter().take(receiver).skip(1) {
                at = offset(at, dir);
                let now = self.table.info(h.state(at)).kind;
                if let Some(wire) = *wire
                    && matches!(now, Kind::Tripwire | Kind::TripwireHook)
                {
                    let wire = self.table.with_bool(wire, Prop::Attached, attached);
                    h.set_state(at, wire, Flags::NeighborsAndShapes);
                }
            }
        }
    }

    /// Reads the entities on the tripwire and applies the change.
    fn check_tripwire<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let state = h.state(pos);
        let i = self.table.info(state);
        let down = h.entity_count(pos, line_box(i.attached), Entities::All) > 0;
        if down != i.powered {
            let new = self.table.with_bool(state, Prop::Powered, down);
            h.set_state(pos, new, Flags::NeighborsAndShapes);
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

    // ponytail: nothing hits a target yet, so it only loses a power that no hit gave it.
    // Upgrade path: the projectiles of issue 599.
    pub(crate) fn target_placed<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        if i.power > 0 && !h.has_scheduled_tick(pos, i.block) {
            h.set_state(pos, self.table.with_power(state, 0), Flags::Shapes);
        }
    }

    pub(crate) fn target_tick<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        if self.table.info(state).power > 0 {
            let off = self.table.with_power(state, 0);
            h.set_state(pos, off, Flags::NeighborsAndShapes);
        }
    }
}
