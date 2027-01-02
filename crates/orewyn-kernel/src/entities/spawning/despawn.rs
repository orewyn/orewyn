//! The mobs that leave the players.

use crate::kernel::entities::Role;
use std::collections::BTreeMap;

use orewyn_shared::world::spawning::{Fate, Watched};
use orewyn_shared::world::ticks::TickRandom;

use super::reach::Despawn;
use super::{SALT, chunk_of, distance_sq};
use crate::kernel::entities::Natural;
use crate::kernel::tick::State;

impl State {
    pub(super) fn despawn(
        &mut self,
        players: &BTreeMap<String, Vec<[f64; 3]>>,
        Despawn { gone, kept }: &mut Despawn,
    ) {
        for id in self.entities.all.with(Role::Natural) {
            let Some(e) = self.entities.all.get(&id) else {
                continue;
            };
            // As in vanilla, a leashed mob stays.
            let Some(mob) = e.natural.filter(|_| e.leash.is_none()) else {
                continue;
            };
            let at = chunk_of(e.position);
            let Some(chunks) = self.chunks.get(e.world()) else {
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
            let near = players.get(e.world()).into_iter().flatten();
            let nearest = near
                .map(|p| distance_sq(*p, e.position))
                .min_by(f64::total_cmp);
            let step = spawning.idle_step(chunks, kind.name, mob.category, e.position.into());
            let (age, idle) = (mob.age.saturating_add(1), mob.idle.saturating_add(step));
            let fate = nearest.map_or(Fate::Stays, |distance_sq| {
                let seed = chunks.seed().cast_unsigned();
                let watched = Watched {
                    distance_sq,
                    age,
                    idle,
                    roll: TickRandom::new(&[seed, self.tick, SALT, id.0]).next_u64(),
                    category: mob.category,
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
        for (id, mob) in kept.drain(..) {
            if let Some(e) = self.entities.all.get_mut(&id) {
                e.natural = Some(mob);
            }
        }
        for id in gone.drain(..) {
            self.remove_entity(id);
        }
    }
}
