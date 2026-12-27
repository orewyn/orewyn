//! The spawn cycle in the tick: despawns the mobs that left the players, then spawns as
//! each world's provider says ([ADR-0275](../../../../../docs/adr/ADR-0275-the-spawn-cycle.md)).

use std::collections::{BTreeMap, BTreeSet};

mod add;
mod despawn;
mod inhabit;
mod newborn;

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
        let players = self.players_who_count();
        self.despawn(&players);
        self.populate_new_chunks();
        for chunks in self.chunks.values_mut() {
            chunks.read_loaded_starts();
        }
        let worlds: Vec<String> = self
            .chunks
            .iter()
            .filter(|(world, c)| c.providers.spawning.is_some() && players.contains_key(*world))
            .map(|(world, _)| world.clone())
            .collect();
        for world in worlds {
            let feet = players.get(&world).map_or(&[][..], Vec::as_slice);
            self.spawn_in_world(&world, feet);
        }
    }

    /// The feet of the players of each world who are no spectator.
    fn players_who_count(&self) -> BTreeMap<String, Vec<[f64; 3]>> {
        let mut players: BTreeMap<String, Vec<[f64; 3]>> = BTreeMap::new();
        for (entity, world) in &self.members {
            let client = self.worlds.client_of(*entity);
            if client.is_some_and(|c| c.mode == GameMode::Spectator) {
                continue;
            }
            if let Some(p) = self.activity.positions.get(entity) {
                players
                    .entry(world.clone())
                    .or_default()
                    .push([p.x, p.y, p.z]);
            }
        }
        players
    }

    fn spawn_in_world(&mut self, world: &str, players: &[[f64; 3]]) {
        let rules = self.rules_of(world);
        if !rules.bool(SPAWN_MOBS) {
            return;
        }
        let day_time = self.time_of(world).day;
        let border = self.border_of(world).bounds();
        let spawn_point = self.worlds.row(world).map(|r| r.spawn.into());
        let mut chunks = self.spawn_chunks(world, players);
        let (mobs, bodies) = self.living_in(world, players);
        self.index_structures(world, &mut chunks);
        let Some(view) = self.chunks.get(world) else {
            return;
        };
        let Some(spawning) = &view.providers.spawning else {
            return;
        };
        let plugins = self.spawn_rules();
        let declared: Vec<&SpawnRule> = plugins.iter().map(|(_, rule)| *rule).collect();
        let cycle = Cycle {
            seed: view.seed(),
            tick: self.tick,
            day_time,
            players,
            mobs: &mobs,
            rules: &declared,
            bodies: &bodies,
            chunks: &chunks,
            spawn_point,
            border,
            monsters: rules.bool(SPAWN_MONSTERS),
        };
        // The plugin and category of each mob, before the borrow of the rules ends.
        let new: Vec<(NewMob, Option<(String, Category)>)> = spawning
            .cycle(view, &cycle)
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

    /// The simulated chunks near a player.
    fn spawn_chunks(&self, world: &str, players: &[[f64; 3]]) -> Vec<ChunkPos> {
        let Some(chunks) = self.chunks.get(world) else {
            return Vec::new();
        };
        let mut near = BTreeSet::new();
        for &player in players {
            let at = chunk_of(player);
            for x in at.x - REACH..=at.x + REACH {
                for z in at.z - REACH..=at.z + REACH {
                    let middle = [(x << 4) + 8, (z << 4) + 8].map(f64::from);
                    let [dx, dz] = [middle[0] - player[0], middle[1] - player[2]];
                    let [bx, bz] = [x << 4, z << 4];
                    if dx * dx + dz * dz < 128.0 * 128.0
                        && chunks.full(ChunkPos { x, z }).is_some()
                        && self.activity.in_footprint(world, bx, bz)
                    {
                        near.insert((x, z));
                    }
                }
            }
        }
        near.into_iter().map(|(x, z)| ChunkPos { x, z }).collect()
    }

    /// The mobs that count towards the caps, and the bodies that take up room.
    pub(crate) fn living_in(
        &self,
        world: &str,
        players: &[[f64; 3]],
    ) -> (Vec<Counted<'static>>, Vec<Aabb>) {
        let mut mobs = Vec::new();
        let (width, height) = PLAYER;
        let mut bodies: Vec<Aabb> = players
            .iter()
            .map(|&p| Aabb::of_entity(p, width, height))
            .collect();
        for (_, e) in self.entities.all.of(world) {
            let size = e.natural.map(|n| (n.width, n.height)).or_else(|| {
                e.living
                    .as_ref()
                    .map(|b| (b.build.width.into(), b.build.heights[0].into()))
            });
            if let Some((width, height)) = size {
                bodies.push(Aabb::of_entity(e.position, width, height));
            }
            if let Some(mob) = e.natural
                && let Some(kind) = e.kind.info()
            {
                mobs.push(Counted {
                    kind: kind.name,
                    category: mob.category,
                    position: e.position,
                });
            }
        }
        (mobs, bodies)
    }
}

fn chunk_of([x, _, z]: [f64; 3]) -> ChunkPos {
    let block = crate::kernel::drops::block_of([x, 0.0, z]);
    ChunkPos::of_block(block[0], block[2])
}

fn distance_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum()
}
