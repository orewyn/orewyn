//! What players and entities do to a block: before a player breaks it (`playerWillDestroy`),
//! and when an entity reaches into it (`entityInside`).

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::Prop;
use crate::vanilla::redstone::{Flags, Host, Kind, Redstone};

impl Redstone {
    /// A player is about to break the block at `pos` (`playerWillDestroy`). Shears disarm a
    /// tripwire first, so that its hooks let go without a signal. Without drops, the base of
    /// a piston head goes before the head would break it and drop it.
    pub fn will_destroy<H: Host>(&self, h: &mut H, pos: BlockPos, shears: bool, drops: bool) {
        let state = h.state(pos);
        let info = self.table.info(state);
        if shears && info.kind == Kind::Tripwire {
            let disarmed = self.table.with_bool(state, Prop::Disarmed, true);
            h.set_state(pos, disarmed, Flags::SHAPES);
        }
        if !drops && info.kind == Kind::PistonHead {
            self.remove_base(h, pos, &info);
        }
    }

    /// `entityInside`: an entity touches the plate, button or tripwire at `pos`.
    pub fn entity_inside<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let state = h.state(pos);
        match self.table.info(state).kind {
            Kind::Plate { .. } | Kind::WeightedPlate { .. } => self.plate_entered(h, pos, state),
            Kind::Button { .. } => self.button_entered(h, pos, state),
            Kind::Tripwire => self.tripwire_entered(h, pos, state),
            _ => {}
        }
    }
}
