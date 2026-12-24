//! The engine and its hooks, one for each hook that vanilla calls on a block.

use orewyn_shared::world::{BlockPos, BlockRegistry};

use crate::vanilla::redstone::blocks::tripwire::Change;
use crate::vanilla::redstone::state::{Kind, Prop, Table};
use crate::vanilla::redstone::{BlockId, Direction, Host};

/// The redstone engine of one block registry. It holds only tables, so it is shared and every
/// hook takes `&self`; a hook may run inside another one, as in vanilla. Position hooks act on
/// the state that the host has at the position.
#[derive(Debug, Clone)]
pub struct Redstone {
    pub(crate) table: Table,
    pub(crate) air: u32,
    /// The default states of `piston_head` and `moving_piston`.
    pub(crate) head: u32,
    pub(crate) moving: u32,
}

impl Redstone {
    /// Decodes the states of a registry.
    #[must_use]
    pub fn new(registry: &BlockRegistry) -> Self {
        Self {
            table: Table::new(registry),
            air: registry.state_id("minecraft:air", &[]).unwrap_or(0),
            head: registry.state_id("minecraft:piston_head", &[]).unwrap_or(0),
            moving: registry
                .state_id("minecraft:moving_piston", &[])
                .unwrap_or(0),
        }
    }

    /// The block of a state, which is what a scheduled tick and an update name.
    #[must_use]
    pub fn block_of(&self, state: u32) -> BlockId {
        self.table.info(state).block
    }

    /// Whether this engine gives the block of the state a behaviour.
    #[must_use]
    pub fn handles(&self, state: u32) -> bool {
        !matches!(
            self.table.info(state).kind,
            Kind::Other | Kind::Air | Kind::Slime | Kind::Honey
        )
    }

    /// Whether the state is a comparator, which reads the signals of the blocks next to it.
    pub(crate) fn is_comparator(&self, state: u32) -> bool {
        self.table.info(state).kind == Kind::Comparator
    }

    /// The state that a player places for `state` (`getStateForPlacement`): dust takes its
    /// connections and a repeater its lock. Facing is the caller's work.
    #[must_use]
    pub fn placement_state<H: Host>(&self, h: &H, pos: BlockPos, state: u32) -> u32 {
        let i = self.table.info(state);
        match i.kind {
            Kind::Wire => {
                let cross = self.cross(state);
                self.connection_state(h, cross, pos)
            }
            Kind::Tripwire => self.tripwire_placement(h, pos, state),
            Kind::Repeater => {
                let locked = self.is_locked(h, pos, &i);
                self.table.with_bool(state, Prop::Locked, locked)
            }
            Kind::NoteBlock => self.with_instrument_at(h, pos, state),
            Kind::Shelf => {
                let powered = self.has_neighbor_signal(h, pos);
                self.table.with_bool(state, Prop::Powered, powered)
            }
            _ => state,
        }
    }

    /// `setPlacedBy`: runs once, after a player or a plugin placed the block.
    pub fn placed_by<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let state = h.state(pos);
        let i = self.table.info(state);
        if matches!(i.kind, Kind::Piston { .. }) {
            self.check_piston(h, pos);
            return;
        }
        if i.kind == Kind::TripwireHook {
            self.calculate_line(h, pos, state, Change::Placed);
        }
        if i.is_diode() && self.should_turn_on(h, pos, &i) {
            h.schedule_tick(
                pos,
                i.block,
                1,
                crate::vanilla::redstone::TickPriority::Normal,
            );
        }
    }

    /// `onPlace`: the state at `pos` changed from `old`.
    pub fn placed<H: Host>(&self, h: &mut H, pos: BlockPos, old: u32) {
        let state = h.state(pos);
        let i = self.table.info(state);
        let same_block = self.table.info(old).block == i.block;
        match i.kind {
            Kind::Wire if !same_block => self.wire_placed(h, pos, state),
            Kind::Torch | Kind::WallTorch => Self::notify_all(h, pos, i.block),
            Kind::Repeater | Kind::Comparator => Self::update_front(h, pos, &i),
            Kind::Tnt if !same_block => self.tnt_check(h, pos),
            Kind::Piston { .. } if !same_block && h.moving(pos).is_none() => {
                self.check_piston(h, pos);
            }
            Kind::Tripwire if !same_block => self.update_line(h, pos, state),
            Kind::Target if !same_block => self.target_placed(h, pos, state),
            Kind::Observer if !same_block => self.observer_placed(h, pos, state),
            Kind::Rail | Kind::PoweredRail | Kind::DetectorRail if !same_block => {
                self.rail_placed(h, pos);
            }
            Kind::Hopper if !same_block => self.hopper_check(h, pos, state),
            Kind::CopperBulb if !same_block => self.bulb_check(h, pos, state),
            Kind::Shelf => self.shelf_placed(h, pos, state, old),
            // A struck rod that cleaning changed still has to let go.
            Kind::LightningRod if !same_block && i.powered => Self::rod_placed(h, pos, &i),
            _ => {}
        }
    }

    /// `affectNeighborsAfterRemoval`: the block of `old` is gone from `pos`. The host calls it
    /// only when the block changed. `moved` is true for a piston.
    pub fn removed<H: Host>(&self, h: &mut H, pos: BlockPos, old: u32, moved: bool) {
        let i = self.table.info(old);
        if i.kind == Kind::PistonHead {
            // The head takes its base with it, however it goes.
            self.head_removed(h, pos, &i);
            return;
        }
        if moved {
            return;
        }
        match i.kind {
            Kind::Wire => self.wire_removed(h, pos, old),
            Kind::Torch | Kind::WallTorch => Self::notify_all(h, pos, i.block),
            Kind::Repeater | Kind::Comparator => Self::update_front(h, pos, &i),
            Kind::Lever | Kind::Button { .. } if i.powered => Self::notify_attached(h, pos, &i),
            Kind::LightningRod if i.powered => Self::notify_rod(h, pos, &i),
            Kind::Plate { .. } | Kind::WeightedPlate { .. } if i.powered || i.power > 0 => {
                Self::notify_plate(h, pos, i.block);
            }
            Kind::Tripwire => {
                let cut = self.table.with_bool(old, Prop::Powered, true);
                self.update_line(h, pos, cut);
            }
            Kind::TripwireHook => self.hook_removed(h, pos, old),
            // A powered observer always waits for the tick that turns it off.
            Kind::Observer if i.powered => Self::notify_behind(h, pos, &i),
            Kind::Rail | Kind::PoweredRail | Kind::DetectorRail => Self::rail_removed(h, pos, &i),
            Kind::Shelf => self.shelf_unchain(h, pos, &i),
            _ => {}
        }
    }

    /// `neighborChanged`: a neighbour of `pos` changed; `source` is the block that changed.
    pub fn neighbor_changed<H: Host>(&self, h: &mut H, pos: BlockPos, source: BlockId) {
        let state = h.state(pos);
        let i = self.table.info(state);
        match i.kind {
            Kind::Wire => self.wire_neighbor_changed(h, pos, state),
            Kind::Torch | Kind::WallTorch => self.torch_neighbor_changed(h, pos, &i),
            Kind::Repeater | Kind::Comparator => self.diode_neighbor_changed(h, pos, &i),
            Kind::Lamp => self.lamp_neighbor_changed(h, pos, state),
            Kind::Door { .. } if source != i.block => self.door_neighbor_changed(h, pos, state),
            Kind::Trapdoor { .. } | Kind::Gate => self.openable_neighbor_changed(h, pos, state),
            Kind::Tnt => self.tnt_check(h, pos),
            Kind::Rail | Kind::PoweredRail | Kind::DetectorRail => {
                self.rail_neighbor_changed(h, pos, state, source);
            }
            Kind::Piston { .. } => self.check_piston(h, pos),
            Kind::PistonHead => self.head_neighbor_changed(h, pos, &i, source),
            Kind::Hopper => self.hopper_check(h, pos, state),
            Kind::NoteBlock => self.note_neighbor_changed(h, pos, state),
            Kind::Bell => self.bell_neighbor_changed(h, pos, state),
            Kind::CopperBulb => self.bulb_check(h, pos, state),
            Kind::Dispenser => self.dispenser_check(h, pos, state),
            Kind::Crafter => self.crafter_check(h, pos, state),
            Kind::Shelf => self.shelf_check(h, pos, state),
            Kind::BigDripleaf => self.dripleaf_neighbor_changed(h, pos, state),
            _ => {}
        }
    }

    /// A scheduled tick (dropped if the block changed), or a daylight detector's clock.
    pub fn tick<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let state = h.state(pos);
        match self.table.info(state).kind {
            Kind::Torch | Kind::WallTorch => self.torch_tick(h, pos, state),
            Kind::Repeater => self.repeater_tick(h, pos, state),
            Kind::Comparator => self.refresh_comparator(h, pos, state),
            Kind::Button { .. } => self.button_tick(h, pos, state),
            Kind::LightningRod => self.rod_tick(h, pos, state),
            Kind::Plate { .. } | Kind::WeightedPlate { .. } => self.plate_tick(h, pos, state),
            Kind::Lamp => self.lamp_tick(h, pos, state),
            Kind::Tripwire => self.tripwire_tick(h, pos),
            Kind::TripwireHook => self.calculate_line(h, pos, state, Change::Ticked),
            Kind::Target => self.target_tick(h, pos, state),
            Kind::Observer => self.observer_tick(h, pos, state),
            Kind::DetectorRail => self.detector_tick(h, pos, state),
            Kind::BigDripleaf => self.dripleaf_tick(h, pos, state),
            Kind::DaylightDetector => self.read_daylight(h, pos, state),
            Kind::Dispenser | Kind::Crafter => h.dispense(pos),
            _ => {}
        }
    }

    /// `updateShape`: the new state of `state` at `pos`, whose neighbour in `dir` changed. Air
    /// means that the block lost its support: the host destroys it.
    #[must_use]
    pub fn update_shape<H: Host>(
        &self,
        h: &mut H,
        pos: BlockPos,
        state: u32,
        dir: Direction,
    ) -> u32 {
        let i = self.table.info(state);
        match i.kind {
            Kind::Observer => {
                Self::observer_saw(h, pos, &i, dir);
                state
            }
            Kind::Wire => self.wire_shape(h, pos, state, dir),
            Kind::NoteBlock if matches!(dir, Direction::Down | Direction::Up) => {
                self.with_instrument_at(h, pos, state)
            }
            Kind::PistonHead => self.head_shape(h, pos, state, dir),
            Kind::Tripwire => self.tripwire_shape(h, pos, state, dir),
            _ if Self::lost_support(h, pos, &i, dir) => self.air,
            Kind::Repeater => self.repeater_shape(h, pos, state, dir),
            Kind::Door { .. } => self.door_shape(h, pos, state, dir),
            _ => state,
        }
    }

    /// `updateIndirectNeighbourShapes`: the diagonal shape updates of dust, which the host asks
    /// for before and after the shape updates of a change.
    pub fn indirect_shape_updates<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        if self.table.info(state).kind == Kind::Wire {
            self.wire_indirect(h, pos, state);
        }
    }
}
