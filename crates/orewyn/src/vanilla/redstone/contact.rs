//! The hooks of entities and of the tools that players use on blocks.

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::{Kind, Prop};
use crate::vanilla::redstone::{Flags, Host, Redstone};

impl Redstone {
    /// Whether entities that touch a block of the state matter to it.
    #[must_use]
    pub fn touches(&self, state: u32) -> bool {
        matches!(
            self.table.info(state).kind,
            Kind::Plate { .. } | Kind::WeightedPlate { .. } | Kind::Tripwire | Kind::DetectorRail
        )
    }

    /// Shears are about to break the block at `pos` (`playerWillDestroy`): a tripwire is
    /// disarmed first, so that its hooks let go without a signal.
    pub fn sheared<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let state = h.state(pos);
        if self.table.info(state).kind == Kind::Tripwire {
            let disarmed = self.table.with_bool(state, Prop::Disarmed, true);
            h.set_state(pos, disarmed, Flags::Shapes);
        }
    }

    /// `entityInside`: an entity touches the plate, button, tripwire or detector rail at
    /// `pos`.
    pub fn entity_inside<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let state = h.state(pos);
        match self.table.info(state).kind {
            Kind::Plate { .. } | Kind::WeightedPlate { .. } => self.plate_entered(h, pos, state),
            Kind::Button { .. } => self.button_entered(h, pos, state),
            Kind::Tripwire => self.tripwire_entered(h, pos, state),
            Kind::DetectorRail => self.detector_entered(h, pos, state),
            _ => {}
        }
    }
}
