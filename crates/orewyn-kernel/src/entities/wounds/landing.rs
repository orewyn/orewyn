//! The damage of a fall that a mob lands, to it and to whoever rides it
//! ([ADR-2872](../../../../../docs/adr/ADR-2872-a-fall-that-hurts-a-mount-hurts-its-riders.md)).

use std::collections::BTreeSet;

use crate::kernel::combat::fall_damage;
use crate::kernel::entities::{Entity, goats};
use crate::kernel::environment::fall::Landing;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The mobs that act of the entity type tag `#fall_damage_immune`.
const FALL_IMMUNE: [&str; 11] = [
    "bat",
    "bee",
    "blaze",
    "breeze",
    "chicken",
    "ghast",
    "happy_ghast",
    "magma_cube",
    "parrot",
    "phantom",
    "wither",
];

/// What a frog of 26.4.1 takes less from a fall.
const FROG_FALL_REDUCTION: f32 = 5.0;

impl State {
    /// Hurts a mob that landed after a fall that counts `fallen` blocks. A fall that hurts
    /// it falls on its riders too.
    pub(super) fn fall_on_mob(&mut self, id: EntityId, fallen: f64, landing: Landing) {
        let Some(data) = self.player_settings.combat.clone() else {
            return;
        };
        let (Some(mob), Some(e)) = (self.mob_at(id), self.entities.all.get(&id)) else {
            return;
        };
        let kind = e.kind.info().map(|i| i.name);
        if kind.is_some_and(|name| FALL_IMMUNE.contains(&name)) {
            return;
        }
        let (safer, worse) = Entity::heeded_fall(e);
        let mut damage = fall_damage(&mob.living, fallen - safer, landing.softer * worse);
        if kind == Some("goat") {
            damage -= goats::FALL_REDUCTION;
        }
        if kind == Some("frog") {
            damage -= FROG_FALL_REDUCTION;
        }
        if damage <= 0.0 {
            return;
        }
        // Read first: a mount that dies lets its riders go.
        let seated = self.entities.riding.riders(id).iter();
        let riders: BTreeSet<EntityId> = seated.chain(&e.riders).copied().collect();
        self.hurt_mob(&data, id, landing.kind, damage);
        for rider in riders {
            if self.members.contains_key(&rider) {
                self.fall_on_rider(rider, fallen, landing);
            } else {
                self.fall_on_mob(rider, fallen, landing);
            }
        }
    }
}
