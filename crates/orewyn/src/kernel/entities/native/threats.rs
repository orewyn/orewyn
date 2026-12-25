//! What scares a mob that rolls up.

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The mobs of the tag `undead` of 26.4.1.
///
/// `ponytail:` the tag as the jar has it, not as a data pack may change it. Upgrade path: the
/// entity type tags of the data.
const UNDEAD: [&str; 17] = [
    "bogged",
    "camel_husk",
    "drowned",
    "husk",
    "parched",
    "phantom",
    "skeleton",
    "skeleton_horse",
    "stray",
    "wither",
    "wither_skeleton",
    "zoglin",
    "zombie",
    "zombie_horse",
    "zombie_nautilus",
    "zombie_villager",
    "zombified_piglin",
];

impl State {
    /// The feet of the undead mobs of a world.
    pub(super) fn undead(&self, world: &str) -> Vec<[f64; 3]> {
        let here = self.entities.all.values().filter(|e| e.world == world);
        here.filter(|e| !e.wounds.is_dying())
            .filter(|e| e.kind.info().is_some_and(|k| UNDEAD.contains(&k.name)))
            .map(|e| e.position)
            .collect()
    }

    /// Whether a player sprints or rides.
    pub(super) fn frightens(&self, player: EntityId) -> bool {
        let rides = self
            .entities
            .all
            .values()
            .any(|e| e.riders.contains(&player));
        rides || self.bodies.get(&player).is_some_and(|b| b.stance.sprinting)
    }
}
