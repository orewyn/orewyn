//! `level.change`: a change of blocks for a cause.

use orewyn_shared::world::packed;
use orewyn_shared::world::ticks::Cause;

use super::level::Level;
use orewyn_contracts::contracts::Handle;

impl Level {
    /// Changes blocks for `cause`, which raises its event. Gives the stale sections, or
    /// `None` while the change waits for the plugins that watch the event.
    ///
    /// # Errors
    ///
    /// Another world than the call's, no block, a state that does not exist, a block where no
    /// chunk is loaded, or more than 32,768 blocks in one call.
    pub fn change(
        &mut self,
        world: Handle,
        from: u64,
        cause: Cause,
        blocks: &[(u64, u32)],
    ) -> Result<Option<Vec<u64>>, String> {
        self.check(world)?;
        if blocks.is_empty() {
            return Err("a change needs a block".to_owned());
        }
        let mut changes = Vec::with_capacity(blocks.len());
        for &(at, state) in blocks {
            self.count()?;
            self.known(state)?;
            self.state_at(at)?;
            changes.push((packed::block_at(at).into(), state));
        }
        let from = packed::block_at(from).into();
        let mut applied = false;
        let outdated = self.journaled(None, |editor| {
            applied = editor.caused(from, cause, changes);
            Ok(())
        })?;
        Ok(applied.then_some(outdated))
    }
}
