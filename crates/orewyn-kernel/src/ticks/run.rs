//! The tick step: the scheduled ticks that are due, then random ticks.

use std::collections::BTreeSet;

use orewyn_world::ChunkPos;
use orewyn_world::behaviour::{BlockView, Pos};
use orewyn_world::ticks::{Reaction, TickRandom};

use super::queue::{Due, MAX_PER_TICK};
use super::random;
use crate::blocks::write::Editor;
use crate::tick::State;

/// Keeps the sources of scheduled ticks apart from those of random ticks.
const SCHEDULED: u64 = 0x5CED;

impl State {
    /// Runs the ticks of the chunks that are within the simulation distance of a player.
    pub(crate) fn tick_blocks(&mut self) {
        // Frozen by a test: the clock of blocks stands still (`Pace::freeze_block_ticks`).
        if !self.stats.pace().take_block_tick() {
            // After the chunks counted this tick, so what the actions of the tick scheduled is
            // due as many steps later as its delay says.
            self.chunks.values_mut().for_each(|c| c.ticks.skip());
            return;
        }
        let distance = i32::try_from(self.cfg.simulation_distance).unwrap_or(i32::MAX);
        let mut viewers = self.viewer_chunks();
        for (world, chunks) in &mut self.chunks {
            let mut active = BTreeSet::new();
            for at in viewers.remove(world).unwrap_or_default() {
                let side = |c: i32| c.saturating_sub(distance)..=c.saturating_add(distance);
                for x in side(at.x) {
                    active.extend(side(at.z).map(|z| ChunkPos { x, z }));
                }
            }
            if active.is_empty() {
                continue;
            }
            let changed = self.blocks.changed.entry(world.clone()).or_default();
            let mut editor = Editor { chunks, changed };
            editor.scheduled(&active);
            editor.random(&active, self.cfg.random_tick_speed);
        }
    }
}

impl Editor<'_> {
    fn scheduled(&mut self, active: &BTreeSet<ChunkPos>) {
        let now = self.chunks.now();
        let taken = self.chunks.ticks.blocks.collect(now, MAX_PER_TICK, active);
        for chunk in &taken.chunks {
            self.chunks.touch(*chunk);
        }
        if taken.left {
            tracing::warn!("more than {MAX_PER_TICK} scheduled ticks are due; the rest wait");
        }
        for Due { pos, name } in taken.due {
            let Some(state) = self.chunks.state(pos) else {
                continue;
            };
            // The block that asked is gone: vanilla drops the tick.
            if self.chunks.registry().and_then(|r| r.block_name(state)) != Some(name.as_str()) {
                continue;
            }
            let seed = self.chunks.seed().cast_unsigned();
            let [x, y, z] = pos.map(|v| i64::from(v).cast_unsigned());
            let mut source = TickRandom::new(&[seed, SCHEDULED, x, y, z, now.cast_unsigned()]);
            let reaction = self
                .chunks
                .behaviour(state)
                .map(|b| b.scheduled_tick(&*self.chunks, pos, state, &mut source));
            self.react(reaction.unwrap_or_default());
        }
    }

    fn random(&mut self, active: &BTreeSet<ChunkPos>, per_section: u32) {
        if per_section == 0 || self.chunks.ticks.randomly.is_empty() {
            return;
        }
        let (seed, now) = (self.chunks.seed(), self.chunks.now());
        for &pos in active {
            let Some(chunk) = self.chunks.full(pos) else {
                continue;
            };
            let mut source = random::source(seed, pos, now);
            let picked = random::picks(
                &chunk,
                per_section,
                &self.chunks.ticks.randomly,
                &mut source,
            );
            // Held, it would make the first change copy the chunk.
            drop(chunk);
            for at in picked {
                self.random_tick(at, &mut source);
            }
        }
    }

    fn random_tick(&mut self, pos: Pos, source: &mut TickRandom) {
        let Some(state) = self.chunks.state(pos) else {
            return;
        };
        if self.chunks.ticks.randomly.get(state as usize) != Some(&true) {
            return;
        }
        let reaction = self
            .chunks
            .behaviour(state)
            .map(|b| b.random_tick(&*self.chunks, pos, state, source));
        self.react(reaction.unwrap_or_default());
    }

    fn react(&mut self, reaction: Reaction) {
        for (pos, state) in reaction.blocks {
            self.set(pos, state, true);
        }
        for (pos, delay, priority) in reaction.ticks {
            self.chunks.schedule_tick(pos, delay, priority);
        }
    }
}
