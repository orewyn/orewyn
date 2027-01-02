//! The visit that a plugin asks for: a call with the blocks of a world at a position, which
//! need not hold a claimed block
//! ([ADR-3642](../../../../docs/adr/ADR-3642-a-plugin-asks-for-a-call-with-the-blocks-of-a-world.md)).

use orewyn_contracts::BlockHook;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::packed;

use super::table::Start;
use crate::kernel::tick::State;

impl State {
    /// Calls `visits` of `plugin` for `pos`, if it has a hook that answers calls.
    pub(crate) fn visit(&mut self, world: &str, pos: Pos, plugin: &str) {
        let Some(owner) = self.claims.visitor(plugin) else {
            return;
        };
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        chunks.ticks.claimed.starts.push(Start {
            owner,
            hook: BlockHook::Visit,
            at: packed::block(pos.into()),
            data: None,
        });
        self.run_claimed();
    }
}
