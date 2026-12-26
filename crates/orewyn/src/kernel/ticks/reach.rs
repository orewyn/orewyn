//! The random ticks and the weather ticks of the chunks of one tick. A random tick of a
//! block that a plugin claims is noted for the plugin and runs no rule of the core.

use std::collections::BTreeSet;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::ticks::TickRandom;

use super::random;
use crate::kernel::blocks::react::Reactor;

/// Keeps the draws of the weather ticks apart from those of the random ticks.
const WEATHER_SALT: i64 = 0x1CE;

impl Reactor<'_> {
    pub(super) fn random(&mut self, active: &BTreeSet<ChunkPos>, per_section: u32) {
        let chunks = &*self.editor.chunks;
        let claimed = &chunks.ticks.claimed.active;
        if per_section == 0 || (chunks.ticks.randomly.is_empty() && claimed.is_empty()) {
            return;
        }
        let (seed, now) = (chunks.seed(), chunks.now());
        for &pos in active {
            let Some(chunk) = self.editor.chunks.full(pos) else {
                continue;
            };
            let mut source = random::source(seed, pos, now);
            let ticks = &self.editor.chunks.ticks;
            let states = if ticks.claimed.active.is_empty() {
                &ticks.randomly
            } else {
                &ticks.claimed.active
            };
            let picked = random::picks(&chunk, per_section, states, &mut source);
            // Held, it would make the first change copy the chunk.
            drop(chunk);
            for at in picked {
                self.random_tick(at, &mut source);
            }
        }
    }

    /// Ice, snow and filling cauldrons in some columns of the chunks.
    pub(super) fn weather(&mut self, ticking: &BTreeSet<ChunkPos>, per_section: u32) {
        let (seed, now) = (self.editor.chunks.seed(), self.editor.chunks.now());
        for &chunk in ticking {
            // Other draws than the random ticks of the same chunk.
            let mut source = random::source(seed ^ WEATHER_SALT, chunk, now);
            for (x, z) in random::columns(chunk, per_section, &mut source) {
                let chunks = &*self.editor.chunks;
                let Some(top) = chunks.motion_surface(x, z) else {
                    continue;
                };
                let top = [x, top, z];
                let reactions: Vec<_> = chunks
                    .block_providers()
                    .map(|b| b.weather_tick(chunks, top, &mut source))
                    .collect();
                for reaction in reactions {
                    self.react(reaction);
                }
            }
        }
    }

    fn random_tick(&mut self, pos: Pos, source: &mut TickRandom) {
        let chunks = &*self.editor.chunks;
        let Some(state) = chunks.state(pos) else {
            return;
        };
        let owner = chunks.ticks.claimed.owner.get(state as usize);
        if let Some(&owner) = owner.filter(|&&o| o != 0) {
            let at = orewyn_shared::world::packed::block(pos);
            self.editor.chunks.ticks.claimed.picked.push((owner, at));
            return;
        }
        if chunks.ticks.randomly.get(state as usize) != Some(&true) {
            return;
        }
        let reaction = chunks
            .behaviour(state)
            .map(|b| b.random_tick(chunks, pos, state, source));
        self.react(reaction.unwrap_or_default());
    }
}
