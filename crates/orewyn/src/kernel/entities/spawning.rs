//! The spawn cycle in the tick: despawns the mobs that left the players, then spawns as
//! each world's provider says ([ADR i0207](../../../../../docs/adr/i0207-the-spawn-cycle.md)).

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::game_rules::{SPAWN_MOBS, SPAWN_MONSTERS};
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::spawning::{Cycle, Fate, NewMob, Watched};
use orewyn_shared::world::ticks::TickRandom;

use super::{Entity, Natural, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;

/// Keeps the random numbers of spawning apart from others of the same tick.
const SALT: u64 = 0x4D4F_4253;

/// Chunks around a player that may spawn: the centre within 128 blocks.
const REACH: i32 = 8;

/// The width and height of a player.
const PLAYER: (f64, f64) = (0.6, 1.8);

impl State {
    /// Despawns and spawns the mobs of each world.
    pub(crate) fn tick_spawning(&mut self) {
        let players = self.players_who_count();
        self.despawn(&players);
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
            if let Some(p) = self.parts.positions.get(entity) {
                players
                    .entry(world.clone())
                    .or_default()
                    .push([p.x, p.y, p.z]);
            }
        }
        players
    }

    fn despawn(&mut self, players: &BTreeMap<String, Vec<[f64; 3]>>) {
        let mut gone = Vec::new();
        let mut kept = Vec::new();
        for (&id, e) in &self.entities.all {
            let Some(mob) = e.natural else { continue };
            let at = chunk_of(e.position);
            let Some(chunks) = self.chunks.get(&e.world) else {
                continue;
            };
            if chunks.full(at).is_none() {
                gone.push(id);
                continue;
            }
            let (Some(spawning), Some(kind)) = (&chunks.providers.spawning, e.kind.info()) else {
                continue;
            };
            // A rider stays with what it rides.
            if e.vehicle.is_some() || !self.simulates(e) {
                continue;
            }
            let near = players.get(&e.world).into_iter().flatten();
            let nearest = near
                .map(|p| distance_sq(*p, e.position))
                .min_by(f64::total_cmp);
            let step = spawning.idle_step(chunks, kind.name, e.position);
            let (age, idle) = (mob.age.saturating_add(1), mob.idle.saturating_add(step));
            let fate = nearest.map_or(Fate::Stays, |distance_sq| {
                let seed = chunks.seed().cast_unsigned();
                let watched = Watched {
                    distance_sq,
                    age,
                    idle,
                    roll: TickRandom::new(&[seed, self.tick, SALT, id.0]).next_u64(),
                };
                spawning.fate(kind.name, &watched)
            });
            match fate {
                Fate::Gone => gone.push(id),
                Fate::Near => kept.push((
                    id,
                    Natural {
                        age,
                        idle: 0,
                        ..mob
                    },
                )),
                Fate::Stays => kept.push((id, Natural { age, idle, ..mob })),
            }
        }
        for (id, mob) in kept {
            if let Some(e) = self.entities.all.get_mut(&id) {
                e.natural = Some(mob);
            }
        }
        for id in gone {
            self.remove_entity(id);
        }
    }

    fn spawn_in_world(&mut self, world: &str, players: &[[f64; 3]]) {
        let rules = self.rules_of(world);
        if !rules.bool(SPAWN_MOBS) {
            return;
        }
        let day_time = self.time_of(world).day;
        let border = self.border_of(world).bounds();
        let spawn_point = self.worlds.row(world).map(|r| r.spawn.into());
        let chunks = self.spawn_chunks(world, players);
        let (mobs, bodies) = self.living_in(world, players);
        let Some(view) = self.chunks.get(world) else {
            return;
        };
        let Some(spawning) = &view.providers.spawning else {
            return;
        };
        let cycle = Cycle {
            seed: view.seed(),
            tick: self.tick,
            day_time,
            players,
            mobs: &mobs,
            bodies: &bodies,
            chunks: &chunks,
            spawn_point,
            border,
            monsters: rules.bool(SPAWN_MONSTERS),
        };
        let new = spawning.cycle(view, &cycle);
        let seed = view.seed().cast_unsigned();
        for mob in new {
            self.add_natural(world, seed, &mob);
        }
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
                        && self.parts.in_footprint(world, bx, bz)
                    {
                        near.insert((x, z));
                    }
                }
            }
        }
        near.into_iter().map(|(x, z)| ChunkPos { x, z }).collect()
    }

    /// The mobs that count towards the caps, and the bodies that take up room.
    fn living_in(
        &self,
        world: &str,
        players: &[[f64; 3]],
    ) -> (Vec<(&'static str, [f64; 3])>, Vec<Aabb>) {
        let mut mobs = Vec::new();
        let (width, height) = PLAYER;
        let mut bodies: Vec<Aabb> = players
            .iter()
            .map(|&p| Aabb::of_entity(p, width, height))
            .collect();
        for e in self.entities.all.values().filter(|e| e.world == world) {
            let size = e.natural.map(|n| (n.width, n.height)).or_else(|| {
                e.living
                    .as_ref()
                    .map(|b| (b.build.width.into(), b.build.heights[0].into()))
            });
            if let Some((width, height)) = size {
                bodies.push(Aabb::of_entity(e.position, width, height));
            }
            if e.natural.is_some()
                && let Some(kind) = e.kind.info()
            {
                mobs.push((kind.name, e.position));
            }
        }
        (mobs, bodies)
    }

    pub(crate) fn add_natural(&mut self, world: &str, seed: u64, mob: &NewMob) -> Option<EntityId> {
        let kind = EntityKind::by_name(&mob.kind)?;
        // The entity ID is new in every world, so the UUID is too.
        let id = self.store.spawn();
        let mut random = TickRandom::new(&[seed, self.tick, SALT, id.0]);
        let uuid = uuid::Builder::from_random_bytes(
            (u128::from(random.next_u64()) << 64 | u128::from(random.next_u64())).to_be_bytes(),
        )
        .into_uuid();
        let mut entity = Entity::new(world.to_owned(), uuid, kind, mob.position);
        entity.rotation = [mob.yaw, 0.0];
        entity.natural = Some(Natural {
            width: mob.width,
            height: mob.height,
            age: 0,
            idle: 0,
        });
        self.entities.add(id, entity);
        self.raise_entity(SPAWNED, id);
        Some(id)
    }
}

fn chunk_of([x, _, z]: [f64; 3]) -> ChunkPos {
    let block = crate::kernel::drops::block_of([x, 0.0, z]);
    ChunkPos::of_block(block[0], block[2])
}

fn distance_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum()
}
