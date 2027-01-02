//! The spawn cycle in the tick: despawns the mobs that left the players, then spawns as
//! each world's provider says ([ADR-0275](../../../../docs/adr/ADR-0275-the-spawn-cycle.md)).

use orewyn_shared::world::Vec3;
use std::collections::{BTreeMap, BTreeSet};

mod add;
mod despawn;
mod inhabit;
mod newborn;
mod reach;

use reach::Lists;
pub(crate) use reach::Scratch;

use crate::kernel::tick::State;
use crate::model::GameMode;
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::game_rules::{SPAWN_MOBS, SPAWN_MONSTERS};
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::spawning::{Category, Counted, Cycle, NewMob, SpawnRule};

/// Keeps the random numbers of spawning apart from others of the same tick.
const SALT: u64 = 0x4D4F_4253;

/// The first number of the plugin mobs that the cycle spawns.
const NATURAL_NUMBERS: u32 = 1 << 31;

/// Chunks around a player that may spawn: the centre within 128 blocks.
const REACH: i32 = 8;

/// The width and height of a player.
const PLAYER: (f64, f64) = (0.6, 1.8);

impl State {
    /// Despawns and spawns the mobs of each world.
    pub(crate) fn tick_spawning(&mut self) {
        let mut scratch = std::mem::take(&mut self.spawning);
        self.players_who_count(&mut scratch.players);
        self.despawn(&scratch.players, &mut scratch.despawn);
        self.populate_new_chunks();
        for chunks in self.chunks.values_mut() {
            chunks.read_loaded_starts();
        }
        // The map is in the order of the world names, as the chunks are.
        for (world, feet) in &scratch.players {
            let spawns = self
                .chunks
                .get(world)
                .is_some_and(|c| c.providers.spawning.is_some());
            if spawns && !feet.is_empty() {
                self.spawn_in_world(world, feet, &mut scratch.lists);
            }
        }
        self.spawning = scratch;
    }

    /// Puts the feet of the players of each world who are no spectator into `players`.
    fn players_who_count(&self, players: &mut BTreeMap<String, Vec<[f64; 3]>>) {
        for feet in players.values_mut() {
            feet.clear();
        }
        for (entity, world) in &self.members {
            let mode = self.worlds.with_row(*entity, |row| row.mode);
            if mode == Some(GameMode::Spectator) {
                continue;
            }
            if let Some(p) = self.activity.positions.get(entity) {
                if !players.contains_key(world) {
                    players.insert(world.clone(), Vec::new());
                }
                if let Some(feet) = players.get_mut(world) {
                    feet.push([p.x, p.y, p.z]);
                }
            }
        }
    }

    fn spawn_in_world(&mut self, world: &str, players: &[[f64; 3]], lists: &mut Lists) {
        let rules = self.rules_of(world);
        if !rules.bool(SPAWN_MOBS) {
            return;
        }
        let day_time = self.day_of(world);
        let border = self.border_of(world).bounds();
        let spawn_point = self.worlds.row(world).map(|r| {
            let (x, y, z) = r.spawn;
            Vec3::new(x, y, z)
        });
        self.spawn_chunks(world, players, &mut lists.reach, &mut lists.chunks);
        self.living_in(world, players, &mut lists.mobs, &mut lists.bodies);
        self.index_structures(world, &mut lists.chunks);
        let Some(view) = self.chunks.get(world) else {
            return;
        };
        let Some(spawning) = &view.providers.spawning else {
            return;
        };
        let plugins = self.spawn_rules();
        let declared: Vec<&SpawnRule> = plugins.iter().map(|(_, rule)| *rule).collect();
        lists.feet.clear();
        lists.feet.extend(players.iter().map(|&p| Vec3::from(p)));
        let cycle = Cycle {
            seed: view.seed(),
            tick: self.tick,
            day_time,
            players: &lists.feet,
            mobs: &lists.mobs,
            rules: &declared,
            bodies: &lists.bodies,
            chunks: &lists.chunks,
            spawn_point,
            border,
            monsters: rules.bool(SPAWN_MONSTERS),
        };
        // The plugin and category of each mob, before the borrow of the rules ends.
        let new: Vec<(NewMob, Option<(String, Category)>)> = spawning
            .cycle(&view.near(), &cycle)
            .into_iter()
            .map(|mob| {
                let by = mob.rule.and_then(|r| plugins.get(r));
                let by = by.map(|&(id, rule)| (id.to_owned(), rule.category));
                (mob, by)
            })
            .collect();
        let seed = view.seed().cast_unsigned();
        for (mob, by) in new {
            if let Some(id) = self.add_natural(world, seed, &mob, by) {
                self.outfit(id);
            }
        }
    }

    /// Reads the structures around `chunks` that have mobs of their own, or that a rule of a
    /// plugin names.
    fn index_structures(&mut self, world: &str, chunks: &mut Vec<ChunkPos>) {
        let named: BTreeSet<String> = self
            .spawn_rules()
            .iter()
            .flat_map(|(_, rule)| rule.structures.iter().cloned())
            .collect();
        let Some(view) = self.chunks.get_mut(world) else {
            return;
        };
        let Some(spawning) = view.providers.spawning.clone() else {
            return;
        };
        view.index_structures(chunks, |id| named.contains(id) || spawning.lists_for(id));
    }

    /// Puts the mobs that count towards the caps into `mobs`, and the bodies that take up
    /// room into `bodies`.
    fn living_in(
        &self,
        world: &str,
        players: &[[f64; 3]],
        mobs: &mut Vec<Counted<'static>>,
        bodies: &mut Vec<Aabb>,
    ) {
        mobs.clear();
        bodies.clear();
        let (width, height) = PLAYER;
        bodies.extend(
            players
                .iter()
                .map(|&p| Aabb::of_entity(p.into(), width, height)),
        );
        for (_, e) in self.entities.all.of(world) {
            bodies.extend(crate::kernel::spawners::body_of(e));
            if let Some(mob) = e.natural
                && let Some(kind) = e.kind.info()
            {
                mobs.push(Counted {
                    kind: kind.name,
                    category: mob.category,
                    position: e.position.into(),
                });
            }
        }
    }
}

fn chunk_of([x, _, z]: [f64; 3]) -> ChunkPos {
    let block = crate::kernel::drops::block_of([x, 0.0, z]);
    ChunkPos::of_block(block[0], block[2])
}

fn distance_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum()
}
