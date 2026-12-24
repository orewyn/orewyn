//! The mob of a spawn egg, which appears as one of the spawn cycle does.

use orewyn_shared::world::spawning::NewMob;

use crate::kernel::combat::Difficulty;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::tick::State;

impl State {
    /// The mob of a spawn egg. One that the spawn cycle knows despawns like any other; the
    /// rest, such as a villager or a golem, stay. Returns whether it appeared.
    pub(crate) fn spawn_from_egg(
        &mut self,
        world: &str,
        kind: &str,
        position: [f64; 3],
        yaw: f32,
    ) -> bool {
        let peaceful = self.difficulty_of(world) == Difficulty::Peaceful;
        let Some(chunks) = self.chunks.get(world) else {
            return false;
        };
        if EntityKind::by_name(kind).is_none() {
            return false;
        }
        let seed = chunks.seed().cast_unsigned();
        let spawning = chunks.providers.spawning.as_ref();
        if peaceful && spawning.is_some_and(|s| s.monster(kind)) {
            return false;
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
        true
    }
}
