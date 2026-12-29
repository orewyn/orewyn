//! Monster spawners, ticked as in vanilla
//! ([ADR-0505](../../../../docs/adr/ADR-0505-spawners-count-down-in-the-live-state.md)).
//!
//! A world keeps the places of its spawners (`LiveState::spawners`), taken up when a block
//! is set or a chunk is loaded, with the ticks that each has left. The block entity holds the
//! settings, and the delay is written there when a new one is drawn.
//!
//! `ponytail:` the block entity of each loaded spawner is read in each tick, and a spawner
//! whose chunk left keeps its entry. Upgrade path: keep the player range beside the delay,
//! and drop the entry with the chunk, saving what is left in the block entity.

use orewyn_contracts::Part;
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView, Effect, Pos};
use orewyn_shared::world::game_rules::SPAWNER_BLOCKS_WORK;
use orewyn_shared::world::ticks::TickRandom;

use crate::kernel::blocks::effects::Cue;
use crate::kernel::tick::State;
use crate::model::GameMode;
use crate::model::item::{SpawnEntry, SpawnerSettings};

mod egg;
mod rules;
mod spawn;

pub(crate) use egg::egg_of;
pub(crate) use rules::{Surroundings, body_of, count_in, may_appear};

const BLOCK: &str = "minecraft:spawner";
const ENTITY: &str = "minecraft:mob_spawner";
const SALT: u64 = 0x0063_6167_6500;
const REDRAW: u64 = 0x0072_6564_7261_7700;
/// The level event of the smoke and flames of a spawn.
const SPAWNED: i32 = 2004;

/// What a spawner has counted.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Counted {
    /// The delay of its block entity when the count began.
    saved: i32,
    /// The ticks that are left.
    left: i32,
}

/// The block entity type of the block named `block`, if it is a spawner.
pub(crate) fn entity_of(block: &str) -> Option<&'static str> {
    (block == BLOCK).then_some(ENTITY)
}

impl State {
    /// Takes up the spawner at `pos` of a loaded chunk, keeping what it has counted.
    pub(crate) fn wake_spawner(&mut self, world: &str, pos: Pos) {
        if self.spawner_at(world, pos).is_some()
            && let Some(chunks) = self.chunks.get_mut(world)
        {
            chunks.live.spawners.entry(pos).or_default();
        }
    }

    /// The state of the spawner at `pos`; `None` where there is none.
    fn spawner_at(&self, world: &str, pos: Pos) -> Option<u32> {
        let chunks = self.chunks.get(world)?;
        let state = chunks.state(pos)?;
        entity_of(chunks.registry()?.block_name(state)?)?;
        Some(state)
    }

    /// One tick of every spawner with a player near.
    pub(crate) fn tick_spawners(&mut self) {
        // Which mob a spawner brings is content of `vanilla:mobs`.
        let parts = self.cfg.parts;
        if !parts.on(Part::Mobs) || !parts.on(Part::Spawners) {
            return;
        }
        let all: Vec<(String, Pos, Option<Counted>)> = self
            .chunks
            .iter()
            .flat_map(|(world, c)| {
                let spawners = c.live.spawners.iter();
                spawners.map(move |(&pos, &delay)| (world.clone(), pos, delay))
            })
            .collect();
        for (world, pos, delay) in all {
            if !self.claims_tick(&world, pos) {
                self.tick_spawner(&world, pos, delay);
            }
        }
    }

    fn tick_spawner(&mut self, world: &str, pos: Pos, counted: Option<Counted>) {
        let [x, _, z] = pos;
        let Some(state) = self.spawner_at(world, pos) else {
            // A spawner whose chunk left keeps its count.
            if let Some(chunks) = self.chunks.get_mut(world)
                && chunks.full(ChunkPos::of_block(x, z)).is_some()
            {
                chunks.live.spawners.remove(&pos);
            }
            return;
        };
        if !self.activity.in_footprint(world, x, z)
            || !self.rules_of(world).bool(SPAWNER_BLOCKS_WORK)
        {
            return;
        }
        let format = self.inventories.data.format.clone();
        let nbt = self.chunks.get(world).and_then(|c| c.block_entity(pos));
        let Some(settings) = format.zip(nbt).map(|(f, nbt)| f.spawner(nbt)) else {
            return;
        };
        if !self.player_near(world, pos, settings.player_range) {
            return;
        }
        // A delay that something else wrote starts the count again.
        let counted = counted.filter(|c| c.saved == settings.delay);
        match counted.map_or(settings.delay, |c| c.left) {
            -1 => self.redraw(world, pos, state, &settings),
            left if left <= 0 => self.spawn_from(world, pos, state, &settings),
            left => self.count_down(world, pos, settings.delay, left - 1),
        }
    }

    fn count_down(&mut self, world: &str, pos: Pos, saved: i32, left: i32) {
        if let Some(chunks) = self.chunks.get_mut(world) {
            let counted = Counted { saved, left };
            chunks.live.spawners.insert(pos, Some(counted));
        }
    }

    /// Whether a living player who is no spectator is within `range` of the middle of the
    /// block at `pos`.
    fn player_near(&self, world: &str, pos: Pos, range: i32) -> bool {
        let middle = pos.map(|c| f64::from(c) + 0.5);
        let range = f64::from(range);
        self.players.values().any(|player| {
            let mode = self.worlds.client_of(*player).map(|c| c.mode);
            self.members.get(player).is_some_and(|w| w == world)
                && mode != Some(GameMode::Spectator)
                && !self.deaths.is_dead(*player)
                && self.activity.positions.get(player).is_some_and(|at| {
                    let gap = at.block().into_iter().zip(middle).map(|(a, b)| a - b);
                    gap.map(|d| d * d).sum::<f64>() < range * range
                })
        })
    }

    fn spawner_random(&self, world: &str, pos: Pos, stream: u64) -> TickRandom {
        let [x, y, z] = pos.map(|v| u64::from(v.cast_unsigned()));
        let seed = self
            .chunks
            .get(world)
            .map_or(0, |c| c.seed().cast_unsigned());
        TickRandom::new(&[seed, self.tick, stream, x, y, z])
    }

    /// Draws the next delay and mob, saves both and tells the viewers.
    fn redraw(&mut self, world: &str, pos: Pos, state: u32, settings: &SpawnerSettings) {
        let mut random = self.spawner_random(world, pos, REDRAW);
        let span = u32::try_from(settings.max_delay.saturating_sub(settings.min_delay));
        let extra = span.ok().filter(|&s| s > 0).map(|s| random.next_below(s));
        let extra = extra.and_then(|e| i32::try_from(e).ok()).unwrap_or(0);
        // The delay is a short in the block entity.
        let delay = settings.min_delay.saturating_add(extra);
        let delay = delay.clamp(0, i32::from(i16::MAX));
        let next = drawn(&settings.potentials, &mut random);
        let format = self.inventories.data.format.clone();
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let counted = Counted {
            saved: delay,
            left: delay,
        };
        chunks.live.spawners.insert(pos, Some(counted));
        let Some((format, old)) = format.zip(chunks.block_entity(pos)) else {
            return;
        };
        let new = format.with_spawn(old, delay, next);
        chunks.set_block_entity(pos, new);
        self.block_entity_written(world, pos);
        // The client starts its own count again.
        let reset = Effect::Block {
            action: 1,
            param: 0,
            block: state,
        };
        self.play(world, vec![Cue::new(pos, reset)]);
    }
}

/// One of the potentials, by their weights.
fn drawn<'a>(
    potentials: &'a [(u32, SpawnEntry)],
    random: &mut TickRandom,
) -> Option<&'a SpawnEntry> {
    let weights = potentials.iter().map(|p| p.0);
    let total = weights.fold(0, u32::saturating_add);
    let mut roll = (total > 0).then(|| random.next_below(total))?;
    potentials.iter().find_map(|(weight, entry)| {
        let found = roll < *weight;
        roll = roll.saturating_sub(*weight);
        found.then_some(entry)
    })
}
