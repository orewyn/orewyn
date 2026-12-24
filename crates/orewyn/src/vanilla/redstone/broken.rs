//! What happens before a player breaks a block (`playerWillDestroy`).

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
}
