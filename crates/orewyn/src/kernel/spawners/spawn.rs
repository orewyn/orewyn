//! One spawn of a spawner: the mobs that appear around it.

use orewyn_shared::world::behaviour::{BlockView as _, Effect, Pos};
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::spawning::Cycle;
use orewyn_shared::world::ticks::TickRandom;

use super::SPAWNED;

/// The most mobs that one spawn tries, whatever `SpawnCount` says.
const MOST: i32 = 64;
use crate::kernel::blocks::effects::Cue;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::region::Position;
use crate::kernel::tick::State;
use crate::model::item::{SpawnEntry, SpawnerSettings};
use crate::model::{Difficulty, GameMode};

impl State {
    /// Tries the mobs of one spawn, and draws the next one if any appeared or none can.
    pub(super) fn spawn_from(
        &mut self,
        world: &str,
        pos: Pos,
        state: u32,
        settings: &SpawnerSettings,
    ) {
        let mut random = self.spawner_random(world, pos, super::SALT);
        let next = settings.next.as_ref();
        let next = next.or_else(|| super::drawn(&settings.potentials, &mut random));
        let kind = next.and_then(|n| n.kind.as_deref());
        let Some((next, kind)) = next.zip(kind.and_then(|k| k.strip_prefix("minecraft:"))) else {
            self.redraw(world, pos, state, settings);
            return;
        };
        // A type that the instance does not know waits for the next delay, as in vanilla.
        if EntityKind::by_name(kind).is_none() {
            self.redraw(world, pos, state, settings);
            return;
        }
        let mut spawned = false;
        for _ in 0..settings.count.min(MOST) {
            let feet = around(pos, settings.range, &mut random);
            let yaw = fraction(&mut random) * 360.0;
            if !self.may_appear(world, kind, feet, next) {
                continue;
            }
            if self.nearby(world, kind, pos, settings.range) >= settings.max_nearby {
                self.redraw(world, pos, state, settings);
                return;
            }
            #[allow(clippy::cast_possible_truncation, reason = "an angle below 360")]
            let Some(id) = self.egg_mob(world, kind, feet, yaw as f32) else {
                continue;
            };
            if let Some(nbt) = &next.entity {
                self.wear(id, kind, nbt.clone());
            }
            let smoke = Effect::Level {
                event: SPAWNED,
                data: 0,
            };
            self.play(world, vec![Cue::new(pos, smoke)]);
            spawned = true;
        }
        if spawned {
            self.redraw(world, pos, state, settings);
        }
    }

    fn may_appear(&mut self, world: &str, kind: &str, feet: [f64; 3], next: &SpawnEntry) -> bool {
        let peaceful = self.difficulty_of(world) == Difficulty::Peaceful;
        let day_time = self.time_of(world).day;
        let border = self.border_of(world).bounds();
        let players: Vec<[f64; 3]> = self
            .members
            .iter()
            // The dead and spectators are in nobody's way.
            .filter(|(p, w)| {
                let mode = self.worlds.client_of(**p).map(|c| c.mode);
                *w == world && mode != Some(GameMode::Spectator) && !self.deaths.is_dead(**p)
            })
            .filter_map(|(p, _)| self.activity.positions.get(p).map(Position::block))
            .collect();
        let (_, bodies) = self.living_in(world, &players);
        let Some(view) = self.chunks.get(world) else {
            return false;
        };
        let Some(spawning) = &view.providers.spawning else {
            return false;
        };
        if peaceful && spawning.monster(kind) {
            return false;
        }
        #[allow(clippy::cast_possible_truncation, reason = "a position is in range")]
        let block = feet.map(|c| c.floor() as i32);
        if let Some([(low, high), (sky_low, sky_high)]) = next.light {
            let (sky, lit) = view.light(block).unwrap_or((15, 0));
            let sky = sky.saturating_sub(view.sky_darken());
            if !(low..=high).contains(&lit) || !(sky_low..=sky_high).contains(&sky) {
                return false;
            }
        }
        let cycle = Cycle {
            seed: view.seed(),
            tick: self.tick,
            day_time,
            players: &players,
            mobs: &[],
            rules: &[],
            bodies: &bodies,
            chunks: &[],
            spawn_point: None,
            border,
            monsters: true,
        };
        spawning.spawner_allows(view, &cycle, kind, feet, next.light.is_some())
    }

    /// The entities of type `kind` within `range` of the block of the spawner.
    fn nearby(&self, world: &str, kind: &str, pos: Pos, range: i32) -> i32 {
        let low = pos.map(|c| f64::from(c) - f64::from(range));
        let high = pos.map(|c| f64::from(c) + 1.0 + f64::from(range));
        let area = Aabb {
            min: low,
            max: high,
        };
        let size = self.chunks.get(world);
        let size = size.and_then(|c| c.providers.spawning.as_ref()?.size(kind));
        let (width, height) = size.unwrap_or_default();
        let found = self.entities.all.values().filter(|e| {
            e.world == world
                && e.kind.info().is_some_and(|i| i.name == kind)
                && area.intersects(&Aabb::of_entity(e.position, width, height))
        });
        i32::try_from(found.count()).unwrap_or(i32::MAX)
    }
}

/// A draw from 0 up to 1.
fn fraction(random: &mut TickRandom) -> f64 {
    const STEPS: u32 = 1 << 20;
    f64::from(random.next_below(STEPS)) / f64::from(STEPS)
}

/// A place for a mob around the spawner at `pos`: across by a triangle of `range`, and one
/// block below to one above.
fn around([x, y, z]: Pos, range: i32, random: &mut TickRandom) -> [f64; 3] {
    let mut across = |centre: i32| {
        let lean = fraction(random) - fraction(random);
        f64::from(centre) + lean * f64::from(range) + 0.5
    };
    let (x, z) = (across(x), across(z));
    [x, f64::from(y) + f64::from(random.next_below(3)) - 1.0, z]
}
