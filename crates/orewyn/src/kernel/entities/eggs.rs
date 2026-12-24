//! The mob of a spawn egg, which appears as one of the spawn cycle does.

use orewyn_shared::world::spawning::NewMob;

use crate::kernel::combat::Difficulty;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// The mob that leaves a bucket: as that of a spawn egg, but it never despawns.
    pub(crate) fn release_from_bucket(&mut self, world: &str, kind: &str, position: [f64; 3]) {
        if let Some(id) = self.egg_mob(world, kind, position, 0.0)
            && let Some(entity) = self.entities.all.get_mut(&id)
        {
            entity.natural = None;
        }
    }

    /// The mob of a spawn egg. One that the spawn cycle knows despawns like any other; the
    /// rest, such as a villager or a golem, stay. Returns whether it appeared.
    pub(crate) fn spawn_from_egg(
        &mut self,
        world: &str,
        kind: &str,
        position: [f64; 3],
        yaw: f32,
    ) -> bool {
        self.egg_mob(world, kind, position, yaw).is_some()
    }

    fn egg_mob(
        &mut self,
        world: &str,
        kind: &str,
        position: [f64; 3],
        yaw: f32,
    ) -> Option<EntityId> {
        let peaceful = self.difficulty_of(world) == Difficulty::Peaceful;
        let chunks = self.chunks.get(world)?;
        EntityKind::by_name(kind)?;
        let seed = chunks.seed().cast_unsigned();
        let spawning = chunks.providers.spawning.as_ref();
        if peaceful && spawning.is_some_and(|s| s.monster(kind)) {
            return None;
        }
        let size = spawning.and_then(|s| s.size(kind));
        let (width, height) = size.unwrap_or_default();
        let mob = NewMob {
            kind: kind.to_owned(),
            position,
            yaw,
            width,
            height,
            rule: None,
        };
        let id = self.add_natural(world, seed, &mob, None);
        if size.is_none()
            && let Some(entity) = id.and_then(|id| self.entities.all.get_mut(&id))
        {
            entity.natural = None;
        }
        id
    }
}
