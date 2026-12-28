//! The tick of the block entities that a plugin claims with `block-entity-tick`.
//!
//! `ponytail:` every block entity of the loaded chunks is looked at in each tick while a
//! plugin claims the hook, which also finds those that were there before the plugin started.
//! Upgrade path: keep their places per world, filled at a chunk load, a block set and a new
//! claim table.

use orewyn_contracts::BlockHook;
use orewyn_shared::world::behaviour::{BlockView, Pos};

use crate::kernel::tick::State;

impl State {
    /// Whether a plugin ticks the block entity at `pos`, so that the core does not.
    pub(crate) fn claims_tick(&self, world: &str, pos: Pos) -> bool {
        self.chunks.get(world).is_some_and(|c| {
            let hook = BlockHook::BlockEntityTick;
            c.state(pos)
                .is_some_and(|s| c.ticks.claimed.owner(s, hook).is_some())
        })
    }

    /// Gives the claimed block entities that a player keeps active their tick.
    pub(crate) fn tick_claimed_entities(&mut self) {
        let hook = BlockHook::BlockEntityTick;
        for (world, chunks) in &mut self.chunks {
            if !chunks.ticks.claimed.entities {
                continue;
            }
            let due: Vec<(Pos, u32)> = chunks
                .block_entity_positions()
                .filter(|&[x, _, z]| self.activity.in_footprint(world, x, z))
                .filter_map(|pos| Some((pos, chunks.state(pos)?)))
                .collect();
            for (pos, state) in due {
                chunks.ticks.claimed.note(state, hook, pos, None);
            }
        }
        self.run_claimed();
    }
}
