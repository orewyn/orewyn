//! What players and entities do to a block: before a player breaks it (`playerWillDestroy`),
//! when an entity reaches into it (`entityInside`) or walks on it (`stepOn`).

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::Prop;
use crate::vanilla::redstone::{Flags, Host, Kind, Redstone};

impl Redstone {
    /// Whether entities that touch a block of the state matter to it.
    #[must_use]
    pub fn touches(&self, state: u32) -> bool {
        matches!(
            self.table.info(state).kind,
            Kind::Plate { .. }
                | Kind::WeightedPlate { .. }
                | Kind::Button { wooden: true, .. }
                | Kind::Tripwire
                | Kind::DetectorRail
                | Kind::BigDripleaf
        )
    }

    /// `stepOn`: an entity that does not sneak is on the block at `pos`.
    pub fn step_on<H: Host>(&self, h: &mut H, pos: BlockPos) {
        if self.table.info(h.state(pos)).kind == Kind::RedstoneOre {
            self.light_ore(h, pos);
        }
    }

    /// Redstone ore glows once something touches it; a random tick puts it out.
    pub(crate) fn light_ore<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let state = h.state(pos);
        if !self.table.info(state).lit {
            let lit = self.table.with_bool(state, Prop::Lit, true);
            h.set_state(pos, lit, Flags::ALL);
        }
    }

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

    /// `entityInside`: an entity touches the plate, button, tripwire, detector rail or big
    /// dripleaf at `pos`.
    pub fn entity_inside<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let state = h.state(pos);
        match self.table.info(state).kind {
            Kind::Plate { .. } | Kind::WeightedPlate { .. } => self.plate_entered(h, pos, state),
            Kind::Button { .. } => self.button_entered(h, pos, state),
            Kind::Tripwire => self.tripwire_entered(h, pos, state),
            Kind::DetectorRail => self.detector_entered(h, pos, state),
            Kind::BigDripleaf => self.dripleaf_entered(h, pos, state),
            _ => {}
        }
    }
}
