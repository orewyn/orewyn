//! One spawn of a spawner: the mobs that appear around it.

use orewyn_shared::world::behaviour::{Effect, Pos};
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::ticks::TickRandom;

use super::{SPAWNED, may_appear, rules};

/// The most mobs that one spawn tries, whatever `SpawnCount` says.
const MOST: i32 = 64;
use crate::kernel::blocks::effects::Cue;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::tick::State;
use crate::model::item::SpawnerSettings;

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
        let mut around_it = self.spawn_surroundings(world);
        around_it.bodies = Some(self.living_in(world, &around_it.players).1);
        let mut spawned = false;
        for _ in 0..settings.count.min(MOST) {
            let feet = around(pos, settings.range, &mut random);
            let yaw = fraction(&mut random) * 360.0;
            let view = self.chunks.get(world);
            if !view.is_some_and(|v| {
                may_appear(
                    v,
                    &mut around_it,
                    &self.entities.all,
                    kind,
                    feet,
                    next.light,
                )
            }) {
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
            if let Some(body) = self.entities.all.get(&id).and_then(rules::body_of) {
                around_it.bodies.get_or_insert_default().push(body);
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

    /// The entities of type `kind` within `range` of the block of the spawner.
    fn nearby(&self, world: &str, kind: &str, pos: Pos, range: i32) -> i32 {
        let low = pos.map(|c| f64::from(c) - f64::from(range));
        let high = pos.map(|c| f64::from(c) + 1.0 + f64::from(range));
        let area = Aabb {
            min: low.into(),
            max: high.into(),
        };
        let view = self.chunks.get(world);
        view.map_or(0, |v| {
            rules::count_in(v, &self.entities.all, world, kind, &area)
        })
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
