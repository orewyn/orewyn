//! What scares a mob: the undead one that rolls up, a cat a creeper.

use crate::kernel::entities::wounds::undead;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// The feet of the undead mobs of a world.
    pub(super) fn undead(&self, world: &str) -> Vec<[f64; 3]> {
        let here = self.entities.all.values().filter(|e| e.world == world);
        here.filter(|e| !e.wounds.is_dying())
            .filter(|e| e.kind.info().is_some_and(|k| undead(k.name)))
            .map(|e| e.position)
            .collect()
    }

    /// The feet of the cats and ocelots of a world.
    pub(super) fn cats(&self, world: &str) -> Vec<[f64; 3]> {
        let here = self.entities.all.values().filter(|e| e.world == world);
        here.filter(|e| !e.wounds.is_dying())
            .filter(|e| matches!(e.kind.info().map(|k| k.name), Some("cat" | "ocelot")))
            .map(|e| e.position)
            .collect()
    }

    /// Whether a player sprints or rides.
    pub(crate) fn frightens(&self, player: EntityId) -> bool {
        let rides = self
            .entities
            .all
            .values()
            .any(|e| e.riders.contains(&player));
        rides || self.bodies.get(&player).is_some_and(|b| b.stance.sprinting)
    }
}
