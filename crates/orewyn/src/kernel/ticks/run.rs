//! The tick step: the scheduled ticks of blocks and then of fluids that are due, then random
//! ticks.

use std::collections::BTreeSet;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::game_rules::RANDOM_TICK_SPEED;
use orewyn_shared::world::ticks::TickRandom;

use super::queue::{Due, MAX_PER_TICK};
use super::random;
use crate::kernel::blocks::react::Reactor;
use crate::kernel::blocks::write::Editor;
use crate::kernel::tick::State;

/// The most random ticks in a section, as for the config key.
const MAX_RANDOM_TICKS: i32 = 4096;

/// Keeps the draws of the weather ticks apart from those of the random ticks.
const WEATHER_SALT: i64 = 0x1CE;

/// Which queue a scheduled tick waits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Queue {
    Blocks,
    Fluids,
}

impl Queue {
    /// Keeps the random sources of the two queues apart from each other and from random ticks.
    const fn salt(self) -> u64 {
        match self {
            Self::Blocks => 0x5CED,
            Self::Fluids => 0xF1D0,
        }
    }
}

impl State {
    /// Runs the ticks of the chunks that are within the simulation distance of a player, or
    /// that a ticket keeps ticking.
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
        let watched = self.watched_changes();
        let mut stormy = Vec::new();
        let mut picked = Vec::new();
        self.claims.update(&self.slots);
        for (world, chunks) in &mut self.chunks {
            chunks.live.items = Some(std::sync::Arc::clone(&self.inventories.data));
            chunks.set_day_time(self.worlds.day_time(world));
            let rules = self.rules.of(&self.commands.rules, &self.cfg, world);
            chunks.set_rules(rules);
            self.claims.apply(world, chunks);
            // At most what the config allows: more would stall the tick.
            let speed = rules.int(RANDOM_TICK_SPEED).clamp(0, MAX_RANDOM_TICKS);
            let mut active = BTreeSet::new();
            for at in viewers.remove(world).unwrap_or_default() {
                let side = |c: i32| c.saturating_sub(distance)..=c.saturating_add(distance);
                for x in side(at.x) {
                    active.extend(side(at.z).map(|z| ChunkPos { x, z }));
                }
            }
            // Tickets make the two differ: their outer ring gets no random ticks.
            let mut random = None;
            if !chunks.kept.is_empty() {
                let mut with_tickets = active.clone();
                chunks.kept.ticking(&mut active, &mut with_tickets);
                random = Some(with_tickets);
            }
            if active.is_empty() {
                continue;
            }
            let changed = self.blocks.changed.entry(world.clone()).or_default();
            let mut reactor = Reactor {
                editor: Editor::new(chunks, changed),
                world,
                actor: None,
                watched,
                deferred: &mut self.blocks.deferred,
            };
            reactor.step(
                &active,
                random.as_ref().unwrap_or(&active),
                speed.unsigned_abs(),
            );
            let claimed = std::mem::take(&mut reactor.editor.chunks.ticks.claimed.picked);
            if !claimed.is_empty() {
                picked.push((world.clone(), claimed));
            }
            if reactor.editor.chunks.thunders() {
                stormy.push((world.clone(), random.unwrap_or(active)));
            }
        }
        // ponytail: after the block events of the tick, not before; a claimed set that
        // queues one runs in the next tick.
        self.run_claimed(picked);
        for (world, ticking) in stormy {
            self.strike_lightning(&world, &ticking);
        }
        let pushes: Vec<_> = self
            .blocks
            .changed
            .iter_mut()
            .map(|(world, c)| (world.clone(), std::mem::take(&mut c.pushes)))
            .collect();
        for (world, pushes) in pushes {
            self.push_by_pistons(&world, &pushes);
        }
        self.explode_due();
    }
}

impl Reactor<'_> {
    /// One tick of the blocks of the `active` chunks, in vanilla's order; random ticks only
    /// in the `random` ones.
    pub(crate) fn step(
        &mut self,
        active: &BTreeSet<ChunkPos>,
        random: &BTreeSet<ChunkPos>,
        random_tick_speed: u32,
    ) {
        self.editor.chunks.live.pistons.in_tick = true;
        self.scheduled(Queue::Blocks, active);
        self.scheduled(Queue::Fluids, active);
        self.random(random, random_tick_speed);
        self.weather(random, random_tick_speed);
        self.editor.run_block_events(active);
        self.editor.step_falls(active);
        self.editor.step_carts(active);
        self.editor.tick_moving(active);
        self.editor.chunks.live.pistons.in_tick = false;
    }

    fn scheduled(&mut self, queue: Queue, active: &BTreeSet<ChunkPos>) {
        let now = self.editor.chunks.now();
        let ticks = &mut self.editor.chunks.ticks;
        let ticks = match queue {
            Queue::Blocks => &mut ticks.blocks,
            Queue::Fluids => &mut ticks.fluids,
        };
        let taken = ticks.collect(now, MAX_PER_TICK, active);
        for chunk in &taken.chunks {
            self.editor.chunks.touch(*chunk);
        }
        if taken.left {
            tracing::warn!("more than {MAX_PER_TICK} scheduled ticks are due; the rest wait");
        }
        if queue == Queue::Blocks {
            self.editor.chunks.live.due = taken.due.iter().map(|d| d.pos).collect();
        }
        for Due { pos, name } in taken.due {
            if queue == Queue::Blocks {
                self.editor.chunks.live.due.remove(&pos);
            }
            let chunks = &*self.editor.chunks;
            let Some(state) = chunks.state(pos) else {
                continue;
            };
            let Some(provider) = chunks.behaviour(state) else {
                continue;
            };
            // The block or fluid that asked is gone: vanilla drops the tick.
            let there = match queue {
                Queue::Blocks => chunks.registry().and_then(|r| r.block_name(state)),
                Queue::Fluids => provider.fluid_of(state),
            };
            if there != Some(name.as_str()) {
                continue;
            }
            if queue == Queue::Blocks && provider.live().is_some_and(|l| l.acts(state)) {
                self.editor.live(state, |live, level| live.tick(level, pos));
                continue;
            }
            let seed = chunks.seed().cast_unsigned();
            let [x, y, z] = pos.map(|v| i64::from(v).cast_unsigned());
            let mut source = TickRandom::new(&[seed, queue.salt(), x, y, z, now.cast_unsigned()]);
            let reaction = match queue {
                Queue::Blocks => provider.scheduled_tick(chunks, pos, state, &mut source),
                Queue::Fluids => provider.fluid_tick(chunks, pos, state, &mut source),
            };
            self.react(reaction);
        }
    }

    fn random(&mut self, active: &BTreeSet<ChunkPos>, per_section: u32) {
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
    fn weather(&mut self, ticking: &BTreeSet<ChunkPos>, per_section: u32) {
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
