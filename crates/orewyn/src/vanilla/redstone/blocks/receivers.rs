//! Lamps, doors, trapdoors, fence gates and TNT.

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::{Kind, Prop};
use crate::vanilla::redstone::{Direction, Flags, Host, Redstone, TickPriority, offset};

/// The delay before a lamp goes out.
const LAMP_OFF: u32 = 4;

impl Redstone {
    /// A dispenser or dropper acts 4 ticks after a signal arrives, which the block above it
    /// gets for it too.
    pub(crate) fn dispenser_check<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let powered = self.has_quasi_signal(h, pos);
        let i = self.table.info(state);
        if powered == i.triggered {
            return;
        }
        if powered {
            h.schedule_tick(pos, i.block, 4, TickPriority::Normal);
        }
        let next = self.table.with_bool(state, Prop::Triggered, powered);
        h.set_state(pos, next, Flags::SHAPES);
    }

    /// A crafter acts 4 ticks after a signal arrives at it. Losing the signal ends what it
    /// shows of a craft.
    pub(crate) fn crafter_check<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let powered = self.has_neighbor_signal(h, pos);
        let i = self.table.info(state);
        if powered == i.triggered {
            return;
        }
        let mut next = self.table.with_bool(state, Prop::Triggered, powered);
        if powered {
            h.schedule_tick(pos, i.block, 4, TickPriority::Normal);
        } else {
            next = self.table.with_bool(next, Prop::Crafting, false);
        }
        h.set_state(pos, next, Flags::SHAPES);
    }

    /// A hopper moves nothing while it has a signal (`checkPoweredState`).
    pub(crate) fn hopper_check<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let enabled = !self.has_neighbor_signal(h, pos);
        if enabled != self.table.info(state).enabled {
            let next = self.table.with_bool(state, Prop::Enabled, enabled);
            h.set_state(pos, next, Flags::SHAPES);
        }
    }

    pub(crate) fn lamp_neighbor_changed<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        if i.lit == self.has_neighbor_signal(h, pos) {
            return;
        }
        if i.lit {
            h.schedule_tick(pos, i.block, LAMP_OFF, TickPriority::Normal);
        } else {
            h.set_state(
                pos,
                self.table.with_bool(state, Prop::Lit, true),
                Flags::SHAPES,
            );
        }
    }

    pub(crate) fn lamp_tick<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        if self.table.info(state).lit && !self.has_neighbor_signal(h, pos) {
            h.set_state(
                pos,
                self.table.with_bool(state, Prop::Lit, false),
                Flags::SHAPES,
            );
        }
    }

    /// Sets `open` and `powered` together.
    fn power_openable<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32, powered: bool) {
        let new = self.table.with_bool(state, Prop::Powered, powered);
        let new = self.table.with_bool(new, Prop::Open, powered);
        h.set_state(pos, new, Flags::SHAPES);
    }

    /// Trapdoors and gates follow a change of power, not the power itself.
    ///
    /// `ponytail:` a waterlogged trapdoor does not schedule its water. Upgrade path: the
    /// fluid ticks of milestone 0.2.3 in [`Host`].
    pub(crate) fn openable_neighbor_changed<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let powered = self.has_neighbor_signal(h, pos);
        if powered != self.table.info(state).powered {
            self.power_openable(h, pos, state, powered);
        }
    }

    /// A door reads the power of both halves.
    pub(crate) fn door_neighbor_changed<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        let other = if i.upper {
            Direction::Down
        } else {
            Direction::Up
        };
        let powered =
            self.has_neighbor_signal(h, pos) || self.has_neighbor_signal(h, offset(pos, other));
        if powered != i.powered {
            self.power_openable(h, pos, state, powered);
        }
    }

    /// One half of a door copies the other, so both open together.
    pub(crate) fn door_shape<H: Host>(
        &self,
        h: &H,
        pos: BlockPos,
        state: u32,
        dir: Direction,
    ) -> u32 {
        let i = self.table.info(state);
        let towards_other = if i.upper {
            Direction::Down
        } else {
            Direction::Up
        };
        if dir != towards_other {
            return state;
        }
        let other = h.state(offset(pos, dir));
        let o = self.table.info(other);
        if matches!(o.kind, Kind::Door { .. }) && o.upper != i.upper {
            self.table.with_upper(other, i.upper)
        } else {
            self.air
        }
    }

    pub(crate) fn toggle_open<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) -> bool {
        let open = !self.table.info(state).open;
        h.set_state(
            pos,
            self.table.with_bool(state, Prop::Open, open),
            Flags::SHAPES,
        );
        true
    }

    /// A gate that a player opens swings away from them.
    pub(crate) fn toggle_gate<H: Host>(
        &self,
        h: &mut H,
        pos: BlockPos,
        state: u32,
        facing: Direction,
    ) -> bool {
        let i = self.table.info(state);
        let state = if !i.open && i.facing == facing.opposite() {
            self.table.with_facing(state, facing)
        } else {
            state
        };
        self.toggle_open(h, pos, state)
    }

    /// A gust opens or closes a door, trapdoor or gate that no signal holds, as hands can
    /// (vanilla's `onExplosionHit`). Only the lower half of a door answers.
    pub(crate) fn blow_open<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let i = self.table.info(state);
        let answers = match i.kind {
            Kind::Door { by_hand } => by_hand && !i.upper,
            Kind::Trapdoor { by_hand } => by_hand,
            Kind::Gate => true,
            _ => false,
        };
        if answers && !i.powered {
            self.toggle_open(h, pos, state);
        }
    }

    pub(crate) fn tnt_check<H: Host>(&self, h: &mut H, pos: BlockPos) {
        if self.has_neighbor_signal(h, pos) && h.prime_tnt(pos) {
            h.set_state(pos, self.air, Flags::ALL);
        }
    }
}
