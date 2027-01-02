//! What scares a mob: the undead one that rolls up, a cat a creeper.

use crate::kernel::entities::table::Role;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use orewyn_shared::world::Vec3;

impl State {
    /// The feet of the undead mobs of a world: all of them, as every mob is told the same.
    pub(super) fn undead(&self, world: &str) -> Vec<Vec3> {
        let here = self.entities.all.of(world).map(|(_, e)| e);
        here.filter(|e| !e.wounds.is_dying())
            .filter(|e| {
                let kind = e.kind.info();
                kind.is_some_and(|k| self.kind_in(k.name)("minecraft:undead"))
            })
            .map(|e| e.position.into())
            .collect()
    }

    /// The feet of the cats and ocelots of a world, all of them too.
    pub(super) fn cats(&self, world: &str) -> Vec<Vec3> {
        let here = self.entities.all.of(world).map(|(_, e)| e);
        here.filter(|e| !e.wounds.is_dying())
            .filter(|e| matches!(e.kind.info().map(|k| k.name), Some("cat" | "ocelot")))
            .map(|e| e.position.into())
            .collect()
    }

    /// Whether a player sprints or rides.
    pub(crate) fn frightens(&self, player: EntityId) -> bool {
        let ridden = self.entities.all.peek(Role::Ridden);
        let rides = ridden.iter().any(|id| {
            let e = self.entities.all.get(id);
            e.is_some_and(|e| e.riders.contains(&player))
        });
        rides || self.bodies.get(&player).is_some_and(|b| b.stance.sprinting)
    }
}
