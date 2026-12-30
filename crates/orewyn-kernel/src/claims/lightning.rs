//! A lightning bolt that came down on a block that a plugin claims.

use orewyn_contracts::BlockHook;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::packed;

use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::tick::State;

impl State {
    /// Tells the plugin that claims `lightning-strike` of the block at `pos`: whether it took
    /// the strike. A plugin that failed took it: the claim holds.
    pub(crate) fn strike_claimed(&mut self, world: &str, pos: Pos) -> bool {
        let hook = BlockHook::LightningStrike;
        let Some(owner) = self.station(world, pos, hook) else {
            return false;
        };
        let at = packed::block(pos.into());
        let answer = self.lend(world, owner, Ask::Grow { hook, at });
        self.run_claimed();
        !matches!(answer, Some(Done::Taken(false)))
    }
}
