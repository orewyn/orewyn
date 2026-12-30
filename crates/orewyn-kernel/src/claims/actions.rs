//! What a claim does beside setting blocks: scheduling ticks, block events and effects.

use orewyn_shared::world::behaviour::{BlockView, Effect, Pressing, TouchBox};
use orewyn_shared::world::packed;
use orewyn_shared::world::ticks::TickPriority;

use super::level::Level;
use crate::kernel::blocks::effects::Cue;
use orewyn_contracts::contracts::Handle;

impl Level {
    pub(super) fn state_at(&self, at: u64) -> Result<u32, String> {
        let state = self.chunks.state(packed::block_at(at).into());
        state.ok_or_else(|| "the block is not loaded".to_owned())
    }

    /// How many entities of `kind` press the box `area` of the block at `at`.
    ///
    /// # Errors
    ///
    /// Another world than the call's.
    pub fn entities_on(
        &mut self,
        world: Handle,
        at: u64,
        area: TouchBox,
        kind: Pressing,
    ) -> Result<u32, String> {
        self.check(world)?;
        Ok(self
            .chunks
            .pressing(packed::block_at(at).into(), area, kind))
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
        let priority = TickPriority::from_value(priority);
        let pos = packed::block_at(at).into();
        let found = self.chunks.schedule_tick_of(pos, block, delay, priority);
        found.then_some(()).ok_or_else(|| "no block".to_owned())
    }

    /// Raises a block event of the block at `at`, which runs with the other block events.
    ///
    /// # Errors
    ///
    /// Another world than the call's, or a block that is not loaded.
    pub fn event(&mut self, world: Handle, at: u64, id: u8, param: u8) -> Result<(), String> {
        self.check(world)?;
        let state = self.state_at(at)?;
        let block = self.chunks.block_of(state);
        let pos = packed::block_at(at).into();
        self.chunks.live.pistons.queue((pos, block, id, param));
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
            .push(Cue::new(packed::block_at(at).into(), effect));
        Ok(())
    }
}
