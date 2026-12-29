//! The tick step: the scheduled ticks of blocks and then of fluids that are due, then random
//! ticks.

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::game_rules::RANDOM_TICK_SPEED;
use orewyn_shared::world::ticks::TickRandom;

use super::queue::{Due, MAX_PER_TICK};
use crate::kernel::blocks::react::Reactor;
use crate::kernel::step_times::StepTimes;
use crate::kernel::tick::State;
use orewyn_contracts::BlockHook;

/// The most random ticks in a section, as for the config key.
const MAX_RANDOM_TICKS: i32 = 4096;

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
    /// Decides whether blocks tick in this tick, before the chunks count it. The count of a
    /// tick that stands is taken back at once, so that what is scheduled during it, whenever
    /// it arrives, is due as many steps later as its delay says.
    pub(crate) fn begin_block_tick(&mut self, paused: bool) {
        // Frozen by a plugin or a test (`Pace::freeze_block_ticks`): the clock of blocks stands
        // still. `ponytail:` a minecart that a player rides stands still too; vanilla moves it.
        self.blocks.stand = paused || self.ticking.stands() || !self.stats.pace().blocks_tick();
        if self.blocks.stand {
            self.skip_block_ticks();
        }
    }

    /// Runs the ticks of the chunks that are within the simulation distance of a player, or
    /// that a ticket keeps ticking.
    pub(crate) fn tick_blocks(&mut self) {
        if self.blocks.stand {
            return;
        }
        self.stats.pace().take_block_step();
        let distance = i32::try_from(self.cfg.simulation_distance).unwrap_or(i32::MAX);
        let mut viewers = self.viewer_chunks();
        let watched = self.watched_changes();
        let claimants = self.routes.claimants().iter();
        self.claims
            .update(&claimants.filter_map(|&i| self.slots.get(i)));
        let mut ticking = Vec::new();
        let mut stormy: Vec<(String, BTreeSet<ChunkPos>)> = Vec::new();
        for (world, chunks) in &mut self.chunks {
            chunks.live.items = Some(Arc::clone(&self.inventories.data));
            chunks.set_day_time(self.worlds.day_time(world));
            let rules = self.rules.of(&self.commands.rules, &self.cfg, world);
            chunks.set_rules(rules);
            self.claims.apply(chunks);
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
            ticking.push((world.clone(), active, random, speed.unsigned_abs()));
        }
        let stats = Arc::clone(&self.stats);
        let times = stats.steps();
        for (world, active, random, speed) in &ticking {
            self.in_world(world, &watched, |reactor| {
                reactor.ticks(active, random.as_ref().unwrap_or(active), *speed, times);
                if reactor.editor.chunks.thunders() {
                    stormy.push((
                        world.clone(),
                        random.clone().unwrap_or_else(|| active.clone()),
                    ));
                }
            });
        }
        // What the plugins answer to the ticks runs before the block events.
        self.run_claimed();
        self.run_block_phase(&ticking, &watched);
        for (world, active, ..) in &ticking {
            self.in_world(world, &watched, |reactor| reactor.moves(active, times));
        }
        self.run_claimed();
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
    /// The scheduled and random ticks of the `active` chunks, random ticks only in the
    /// `random` ones.
    fn ticks(
        &mut self,
        active: &BTreeSet<ChunkPos>,
        random: &BTreeSet<ChunkPos>,
        random_tick_speed: u32,
        times: &StepTimes,
    ) {
        self.editor.chunks.live.pistons.in_tick = true;
        times.time("blocks.scheduled", || {
            self.scheduled(Queue::Blocks, active);
        });
        times.time("blocks.fluids", || self.scheduled(Queue::Fluids, active));
        times.time("blocks.random", || self.random(random, random_tick_speed));
        self.weather(random, random_tick_speed);
    }

    /// What follows the block events: falling blocks, minecarts and moving blocks.
    fn moves(&mut self, active: &BTreeSet<ChunkPos>, times: &StepTimes) {
        times.time("blocks.falling", || self.editor.step_falls(active));
        self.editor.step_carts(active);
        self.editor.tick_moving(active);
        self.editor.chunks.live.pistons.in_tick = false;
    }

    /// One tick of the blocks of the `active` chunks, in vanilla's order.
    pub(crate) fn step(
        &mut self,
        active: &BTreeSet<ChunkPos>,
        random: &BTreeSet<ChunkPos>,
        random_tick_speed: u32,
    ) {
        let untimed = StepTimes::default();
        self.ticks(active, random, random_tick_speed, &untimed);
        self.editor.run_block_events(active);
        self.moves(active, &untimed);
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
            if queue == Queue::Blocks
                && chunks.registry().and_then(|r| r.block_name(state)) == Some(name.as_str())
                && self
                    .editor
                    .chunks
                    .ticks
                    .claimed
                    .note(state, BlockHook::ScheduledTick, pos, None)
            {
                continue;
            }
            let chunks = &*self.editor.chunks;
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
}
