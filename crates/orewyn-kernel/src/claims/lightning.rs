//! A lightning bolt that came down on a block that a plugin claims.

use orewyn_contracts::BlockHook;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::packed;

use crate::kernel::slot::port::Ask;
use crate::kernel::tick::State;

impl State {
    /// Tells the plugin that claims `lightning-strike` of the block at `pos`.
    ///
    /// `ponytail:` the answer of the plugin is not read, as the core does nothing of its own
    /// that it could stop. Upgrade path: take the `bool` off the hook in the next break of
    /// the plugin contract.
    pub(crate) fn strike_claimed(&mut self, world: &str, pos: Pos) {
        let hook = BlockHook::LightningStrike;
        let Some(owner) = self.station(world, pos, hook) else {
            return;
        };
        let at = packed::block(pos.into());
        self.lend(world, owner, Ask::Grow { hook, at });
        self.run_claimed();
    }
}
