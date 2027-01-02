//! The random ticks and the weather ticks of the chunks of one tick. A random tick of a
//! block that a plugin claims is noted for the plugin and runs no rule of the core.

use std::collections::BTreeSet;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::ticks::TickRandom;

use super::random;
use crate::kernel::blocks::react::Reactor;
use orewyn_contracts::BlockHook;

/// Keeps the draws of the weather ticks apart from those of the random ticks.
const WEATHER_SALT: i64 = 0x1CE;

impl Reactor<'_> {
    pub(super) fn random(&mut self, active: &BTreeSet<ChunkPos>, per_section: u32) {
        let chunks = &*self.editor.chunks;
        if per_section == 0 || chunks.ticks.reach().is_empty() {
            return;
        }
        let (seed, now) = (chunks.seed(), chunks.now());
        for &pos in active {
            let Some((min_y, sections)) = self.editor.chunks.ticking_sections(pos) else {
                continue;
            };
            if sections.iter().all(|&n| n == 0) {
                continue;
            }
            let mut source = random::source(seed, pos, now);
            let picks = random::picks(pos, min_y, sections, per_section, &mut source);
            let mut left = &*picks;
            // Looked up again after each tick, which may have changed blocks of the chunk.
            while let Some(next) = self.editor.chunks.first_reached(pos, left) {
                let Some((&at, after)) = left.get(next..).and_then(<[Pos]>::split_first) else {
                    break;
                };
                self.random_tick(at, &mut source);
                left = after;
            }
        }
    }

    /// Ice, snow and filling cauldrons in some columns of the chunks, or the columns for the
    /// plugin that holds the weather ticks.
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
                if chunks.ticks.claimed.weather() {
                    let falls = chunks.falls_at(top);
                    self.editor.chunks.ticks.claimed.note_column(top, falls);
                    continue;
                }
                let reactions: Vec<_> = chunks
                    .block_providers()
                    .map(|b| b.weather_tick(&chunks.near(), top, &mut source))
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
        let claimed = &mut self.editor.chunks.ticks.claimed;
        if claimed.note(state, BlockHook::RandomTick, pos, None) {
            return;
        }
        let chunks = &*self.editor.chunks;
        if chunks.ticks.randomly.get(state as usize) != Some(&true) {
            return;
        }
        let reaction = chunks
            .behaviour(state)
            .map(|b| b.random_tick(&chunks.near(), pos, state, source));
        self.react(reaction.unwrap_or_default());
    }
}
