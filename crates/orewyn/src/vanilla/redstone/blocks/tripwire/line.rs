//! What a hook reads along its line, and the tripwires that it sets.

use orewyn_shared::world::BlockPos;

use super::{Change, REACH, RECHECK};
use crate::vanilla::redstone::state::{Kind, Prop};
use crate::vanilla::redstone::{Direction, Flags, Host, Redstone, TickPriority, offset};

/// What a hook reads along its line.
pub(super) struct Line {
    /// The distance of the other hook, or 0 without one.
    pub(super) receiver: usize,
    /// The tripwires on the way, by distance.
    pub(super) wires: [Option<u32>; REACH],
    pub(super) attached: bool,
    pub(super) powered: bool,
}

impl Redstone {
    /// Walks the line from the hook `state` at `pos` to the other hook.
    pub(super) fn read_line<H: Host>(
        &self,
        h: &mut H,
        pos: BlockPos,
        state: u32,
        change: Change,
    ) -> Line {
        let i = self.table.info(state);
        let dir = i.facing;
        let mut attached = change != Change::Removed;
        let mut powered = false;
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
        Line {
            receiver,
            wires,
            attached,
            powered,
        }
    }

    /// Sets whether the tripwires of a line from the hook at `pos` are attached; `wires` starts
    /// with the unused slot of the hook itself.
    pub(super) fn attach_wires<'a, H: Host>(
        &self,
        h: &mut H,
        pos: BlockPos,
        dir: Direction,
        wires: impl Iterator<Item = &'a Option<u32>>,
        attached: bool,
    ) {
        let mut at = pos;
        for wire in wires.skip(1) {
            at = offset(at, dir);
            let now = self.table.info(h.state(at)).kind;
            if let Some(wire) = *wire
                && matches!(now, Kind::Tripwire | Kind::TripwireHook)
            {
                let wire = self.table.with_bool(wire, Prop::Attached, attached);
                h.set_state(at, wire, Flags::ALL);
            }
        }
    }
}
