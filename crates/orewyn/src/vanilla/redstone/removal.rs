//! The hook for a block that is gone.

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::{Kind, Prop};
use crate::vanilla::redstone::{Host, Redstone};

impl Redstone {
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
            Kind::Lectern if i.powered => Self::notify_under(h, pos, i.block),
            _ => {}
        }
    }
}
