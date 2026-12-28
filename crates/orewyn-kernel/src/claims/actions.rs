//! What a claim does beside setting blocks: scheduling ticks, block events and effects.

use orewyn_shared::world::behaviour::{BlockView, Effect};
use orewyn_shared::world::packed;
use orewyn_shared::world::ticks::TickPriority;

use super::level::Level;
use crate::kernel::blocks::effects::Cue;
use orewyn_contracts::BlockHook;
use orewyn_contracts::contracts::Handle;

impl Level {
    fn state_at(&self, at: u64) -> Result<u32, String> {
        let state = self.chunks.state(packed::block_at(at));
        state.ok_or_else(|| "the block is not loaded".to_owned())
    }

    /// Schedules a tick for the block that is at `at`, `delay` ticks from now.
    ///
    /// # Errors
    ///
    /// Another world than the call's, or a block that is not loaded.
    pub fn schedule(
        &mut self,
        world: Handle,
        at: u64,
        delay: u32,
        priority: i32,
    ) -> Result<(), String> {
        self.check(world)?;
        let state = self.state_at(at)?;
        let block = self.chunks.block_of(state);
        let name = self.chunks.block_name_at_index(block).ok_or("no block")?;
        let priority = TickPriority::from_value(priority);
        self.chunks
            .schedule_tick_of(packed::block_at(at), name, delay, priority);
        Ok(())
    }

    /// Raises a block event of the block at `at`. A claimed one runs in this tick.
    ///
    /// # Errors
    ///
    /// Another world than the call's, or a block that is not loaded.
    pub fn event(&mut self, world: Handle, at: u64, id: u8, param: u8) -> Result<(), String> {
        self.check(world)?;
        let state = self.state_at(at)?;
        let pos = packed::block_at(at);
        let data = u64::from(id) | u64::from(param) << 8;
        let claimed = &mut self.chunks.ticks.claimed;
        if !claimed.note(state, BlockHook::BlockEvent, pos, Some(data)) {
            let block = self.chunks.block_of(state);
            self.chunks.live.pistons.queue((pos, block, id, param));
        }
        Ok(())
    }

    /// Plays a vanilla level event (sounds and particles) at `at`.
    ///
    /// # Errors
    ///
    /// Another world than the call's.
    pub fn effect(&mut self, world: Handle, at: u64, event: i32, data: i32) -> Result<(), String> {
        self.check(world)?;
        let effect = Effect::Level { event, data };
        self.changed
            .cues
            .push(Cue::new(packed::block_at(at), effect));
        Ok(())
    }
}
