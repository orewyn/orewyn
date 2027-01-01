//! What a world's chunks keep for ticks: the queues, and which states random ticks reach.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::ticks::{ChunkTicks, TickPriority};
use orewyn_shared::world::{BlockRegistry, ChunkPos};

use super::active::KeptActive;
use super::queue::{Due, TickQueue};
use crate::kernel::chunks::WorldChunks;

/// The name of the block with `index` in the block registry.
fn block_at_index(registry: &BlockRegistry, index: u32) -> Option<&str> {
    let name = registry.block_names().get(usize::try_from(index).ok()?)?;
    Some(name.as_str())
}

/// The states that random ticks reach, natively or by a claim.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reach<'a> {
    by_state: &'a [bool],
    /// Another number for other states.
    pub(crate) stamp: u64,
}

impl Reach<'_> {
    pub(crate) fn has(self, state: u32) -> bool {
        self.by_state.get(state as usize) == Some(&true)
    }

    /// Whether random ticks reach no state at all.
    pub(super) fn is_empty(self) -> bool {
        self.by_state.is_empty()
    }
}

/// The ticks of one world.
#[derive(Debug, Default)]
pub(crate) struct WorldTicks {
    pub(super) blocks: TickQueue,
    /// Ticks of fluids, which run after those of blocks.
    pub(super) fluids: TickQueue,
    /// By state ID, whether random ticks reach it; empty when they reach no state.
    pub(crate) randomly: Vec<bool>,
    /// Ticks in which blocks did not tick, which their clock does not count.
    skipped: i64,
    /// The states whose random ticks a plugin holds, and what was picked of them.
    pub(crate) claimed: crate::kernel::claims::Claimed,
    pub(super) active: KeptActive,
}

impl WorldTicks {
    /// The states that random ticks reach now.
    pub(crate) fn reach(&self) -> Reach<'_> {
        let claimed = &self.claimed.active;
        Reach {
            by_state: if claimed.is_empty() {
                &self.randomly
            } else {
                claimed
            },
            stamp: self.claimed.stamp(),
        }
    }

    /// Blocks do not tick in this tick.
    pub(crate) fn skip(&mut self) {
        self.skipped = self.skipped.saturating_add(1);
    }
}

impl WorldChunks {
    /// The ticks of a world whose states `self.providers` answers for.
    pub(crate) fn find_random_states(&mut self) {
        let states = self.registry().map_or(0, BlockRegistry::state_count);
        let randomly: Vec<bool> = (0..states)
            .map(|s| {
                let s = u32::try_from(s).unwrap_or(u32::MAX);
                self.behaviour(s).is_some_and(|b| b.ticks_randomly(s))
            })
            .collect();
        if randomly.contains(&true) {
            self.ticks.randomly = randomly;
        }
    }

    /// Moves the ticks of a chunk that reached `full` into the queues.
    pub(crate) fn open_ticks(&mut self, pos: ChunkPos) {
        let Some(chunk) = self.full(pos) else {
            return;
        };
        let now = self.now();
        self.ticks.blocks.open(pos, &chunk.ticks.blocks, now);
        self.ticks.fluids.open(pos, &chunk.ticks.fluids, now);
    }

    /// Drops the ticks of a chunk that left memory.
    pub(crate) fn close_ticks(&mut self, pos: ChunkPos) {
        self.ticks.blocks.close(pos);
        self.ticks.fluids.close(pos);
    }

    /// The ticks that wait in a chunk that is about to be saved.
    pub(crate) fn held_ticks(&self, pos: ChunkPos) -> Option<ChunkTicks> {
        let now = self.now();
        let blocks = self.ticks.blocks.saved(pos, now)?;
        let fluids = self.ticks.fluids.saved(pos, now)?;
        Some(ChunkTicks { blocks, fluids })
    }

    /// Whether ticks of a chunk wait. Their delays change with time, so the chunk must be saved
    /// again when it leaves memory.
    pub(crate) fn has_waiting_ticks(&self, pos: ChunkPos) -> bool {
        self.ticks.blocks.waits(pos) || self.ticks.fluids.waits(pos)
    }

    /// Schedules a tick of the block that is at `pos`, `delay` ticks from now.
    pub(crate) fn schedule_tick(&mut self, pos: Pos, delay: u32, priority: TickPriority) {
        let (Some(state), Some(registry)) = (self.state(pos), self.registry_arc()) else {
            return;
        };
        if let Some(name) = registry.block_name(state) {
            self.schedule_named(pos, name, delay, priority);
        }
    }

    /// Schedules a tick of the block with `index` in the block registry at `pos`, whether or
    /// not it is there yet. Returns false when there is no such block.
    pub(crate) fn schedule_tick_of(
        &mut self,
        pos: Pos,
        index: u32,
        delay: u32,
        priority: TickPriority,
    ) -> bool {
        let Some(registry) = self.registry_arc() else {
            return false;
        };
        let name = block_at_index(&registry, index);
        if let Some(name) = name {
            self.schedule_named(pos, name, delay, priority);
        }
        name.is_some()
    }

    fn schedule_named(&mut self, pos: Pos, name: &str, delay: u32, priority: TickPriority) {
        let at = self.now().saturating_add(i64::from(delay));
        if self.ticks.blocks.schedule(Due { pos, name }, at, priority) {
            self.touch(ChunkPos::of_block(pos[0], pos[2]));
        }
    }

    /// Whether a tick of the block with `index` in the block registry at `pos` waits.
    pub(crate) fn has_tick_of(&self, pos: Pos, index: u32) -> bool {
        let name = self.registry().and_then(|r| block_at_index(r, index));
        name.is_some_and(|name| self.ticks.blocks.has(pos, name))
    }

    /// Schedules a tick of the fluid that is at `pos`, `delay` ticks from now.
    pub(crate) fn schedule_fluid_tick(&mut self, pos: Pos, delay: u32, priority: TickPriority) {
        let Some(name) = self.state(pos).and_then(|s| self.behaviour(s)?.fluid_of(s)) else {
            return;
        };
        let at = self.now().saturating_add(i64::from(delay));
        if self.ticks.fluids.schedule(Due { pos, name }, at, priority) {
            self.touch(ChunkPos::of_block(pos[0], pos[2]));
        }
    }

    /// Asks the provider of the block at `pos` whether it and its fluid want a tick, after the
    /// block was set or told of a neighbour change.
    pub(crate) fn tick_after_update(&mut self, pos: Pos) {
        if let Some(state) = self.state(pos) {
            self.tick_after_update_of(pos, state);
        }
    }

    /// [`Self::tick_after_update`] for a caller that has read the state at `pos`.
    pub(crate) fn tick_after_update_of(&mut self, pos: Pos, state: u32) {
        let Some(provider) = self.behaviour(state) else {
            return;
        };
        let block = provider.tick_after_update(&*self, pos, state);
        let fluid = provider
            .fluid_of(state)
            .and_then(|_| provider.fluid_tick_after_update(&*self, pos, state));
        if let Some((delay, priority)) = block {
            self.schedule_tick(pos, delay, priority);
        }
        if let Some((delay, priority)) = fluid {
            self.schedule_fluid_tick(pos, delay, priority);
        }
    }

    /// The tick of blocks that runs, counted from when the world was opened.
    pub(crate) fn now(&self) -> i64 {
        i64::try_from(self.tick)
            .unwrap_or(i64::MAX)
            .saturating_sub(self.ticks.skipped)
    }
}
