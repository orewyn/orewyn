//! The status effects of a mob that can be hurt: what gives them, their ticks and what clients see,
//! as vanilla does. The rules are the players' ([`crate::kernel::combat`]).
//!
//! `ponytail:` no plugin hears of a change, and wind charged, weaving, oozing and infested
//! do nothing when the mob dies. Upgrade path: `effect-change` for every living entity.

use crate::kernel::combat::{EffectAction, Living};
use crate::kernel::effects::look;
use crate::kernel::entities::Entity;
use crate::kernel::entities::{Role, walker};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Effect, EffectInstance, MetadataValue};

/// The metadata indices of the shared flags, the health, the effect particles and whether
/// they are ambient, and the flags of invisibility and glowing.
const FLAGS: u8 = 0;
const HEALTH: u8 = 9;
const PARTICLES: u8 = 10;
const AMBIENT: u8 = 11;
const INVISIBLE: i8 = 0x20;
const GLOWING: i8 = 0x40;

/// The entity types in `#undead`, without `minecraft:`.
const UNDEAD: [&str; 16] = [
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
];

/// Whether healing hurts a mob of this type and harming heals it.
pub(crate) fn undead(kind: &str) -> bool {
    kind == "zombified_piglin" || UNDEAD.contains(&kind)
}

/// Whether a mob of this type takes this effect, as vanilla does.
fn affects(kind: &str, effect: Effect) -> bool {
    let spider = matches!(kind, "spider" | "cave_spider");
    match effect {
        Effect::Regeneration => !undead(kind),
        Effect::Poison => !undead(kind) && !spider,
        Effect::Wither => !matches!(kind, "wither" | "wither_skeleton"),
        _ => true,
    }
}

/// Sets `jump_strength` or `step_height` of a mob that walks.
fn set_build(e: &mut Entity, name: &str, value: Option<f32>) {
    let own = e.kind.info().and_then(|k| walker(k.name, e.position));
    let (Some(body), Some(own)) = (&mut e.living, own) else {
        return;
    };
    if name == "step_height" {
        body.build.step = value.unwrap_or(own.build.step);
    } else {
        body.build.jump = value.unwrap_or(own.build.jump);
    }
}

/// Sends what the clients of a mob have to see of its health and effects.
pub(super) fn show(e: &mut Entity, living: &Living) {
    let at = |wanted: u8| {
        let mut all = e.metadata.iter();
        all.find(|(i, _)| *i == wanted).map(|(_, v)| v)
    };
    let flags = match at(FLAGS) {
        Some(MetadataValue::Byte(flags)) => *flags,
        _ => 0,
    };
    let seen = look(living);
    let mut wanted = flags & !(INVISIBLE | GLOWING);
    wanted |= if seen.invisible { INVISIBLE } else { 0 };
    wanted |= if seen.glowing { GLOWING } else { 0 };
    let particles = MetadataValue::EffectParticles {
        shown: seen.particles,
        faint: seen.faint,
    };
    let mut news = Vec::new();
    if wanted != flags {
        news.push((FLAGS, MetadataValue::Byte(wanted)));
    }
    let health = MetadataValue::Float(living.health);
    if at(HEALTH) != Some(&health) {
        news.push((HEALTH, health));
    }
    // What was never shown is at its default on the client.
    if at(PARTICLES).map_or(seen.particles != 0, |old| *old != particles) {
        news.push((PARTICLES, particles));
    }
    let ambient = MetadataValue::Bool(seen.ambient);
    if at(AMBIENT).map_or(seen.ambient, |old| *old != ambient) {
        news.push((AMBIENT, ambient));
    }
    e.describe(news);
}

impl State {
    /// Writes back what an effect did to a mob, and shows it.
    fn keep_mob(&mut self, id: EntityId, living: &Living) {
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.wounds.health = Some(living.health);
            e.wounds.effects.clone_from(&living.effects);
            e.wounds.absorption = living.absorption;
            show(e, living);
        }
    }

    /// Gives a mob an effect, unless it is one that it does not take.
    pub(crate) fn give_mob_effect(&mut self, id: EntityId, effect: EffectInstance) {
        let kind = self.entities.all.get(&id).and_then(|e| e.kind.info());
        if !kind.is_some_and(|k| affects(k.name, effect.effect)) {
            return;
        }
        if let Some(mut mob) = self.mob_at(id) {
            mob.living.add_effect(effect);
            self.keep_mob(id, &mob.living);
        }
    }

    /// Takes one effect off a mob, or all of them with `None`.
    pub(crate) fn take_mob_effects(&mut self, id: EntityId, only: Option<Effect>) {
        let Some(mut mob) = self.mob_at(id) else {
            return;
        };
        let had: Vec<Effect> = mob.living.effects.iter().map(|e| e.effect).collect();
        for effect in had.into_iter().filter(|&e| only.is_none_or(|o| o == e)) {
            mob.living.remove_effect(effect);
        }
        self.keep_mob(id, &mob.living);
    }

    /// Sets an attribute of a mob that it heeds, or gives it its own again with `None`.
    ///
    /// `ponytail:` `max_health`, `jump_strength` and `step_height` only, gone when the mob
    /// unloads. Upgrade path: the attribute table of each type, saved with the mob.
    pub(crate) fn set_mob_attribute(&mut self, id: EntityId, name: &str, value: Option<f64>) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the ranges of the attributes fit"
        )]
        let value = value.map(|v| v as f32);
        match name {
            "max_health" => self.set_mob_max_health(id, value),
            "jump_strength" | "step_height" => {
                if let Some(e) = self.entities.all.get_mut(&id) {
                    set_build(e, name, value);
                }
            }
            _ => {}
        }
    }

    /// Keeps the health that the mob has, up to the new maximum.
    fn set_mob_max_health(&mut self, id: EntityId, max: Option<f32>) {
        let Some(health) = self.mob_at(id).map(|mob| mob.living.health) else {
            return;
        };
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.max_health = max;
        }
        if let Some(mut mob) = self.mob_at(id) {
            mob.living.health = health.min(mob.living.max_health());
            self.keep_mob(id, &mob.living);
        }
    }

    /// Heals a mob by an instant effect.
    pub(crate) fn heal_mob(&mut self, id: EntityId, amount: f32) {
        if let Some(mut mob) = self.mob_at(id) {
            mob.living.heal(amount);
            self.keep_mob(id, &mob.living);
        }
    }

    /// One tick of the effects of each mob that a player keeps active.
    pub(crate) fn tick_mob_effects(&mut self) {
        let mut ids = self.entities.all.with(Role::Affected);
        ids.retain(|id| {
            let e = self.entities.all.get(id);
            e.is_some_and(|e| self.simulates(e))
        });
        // An effect that never ends is timed by the age of its entity.
        let age = i32::try_from(self.tick % u64::from(u32::MAX >> 1)).unwrap_or(0);
        for id in ids {
            self.tick_effects_of_mob(id, age);
        }
    }

    fn tick_effects_of_mob(&mut self, id: EntityId, age: i32) {
        let Some(mut mob) = self.mob_at(id) else {
            return;
        };
        let mut harms = Vec::new();
        mob.living
            .tick_effects(age, &mut |living, action| match action {
                EffectAction::Heal(amount) => living.heal(amount),
                EffectAction::Magic(amount) => harms.push(("magic", amount)),
                EffectAction::Wither(amount) => harms.push(("wither", amount)),
                EffectAction::Exhaust(_) | EffectAction::Feed(_) => {}
            });
        // Counting down changes nothing that a client sees.
        if let Some(e) = self.entities.all.get_mut(&id) {
            let health = mob.living.health;
            if e.wounds
                .health
                .is_some_and(|h| h.to_bits() != health.to_bits())
            {
                e.wounds.health = Some(health);
            }
            e.wounds.effects.clone_from(&mob.living.effects);
            e.wounds.absorption = mob.living.absorption;
            show(e, &mob.living);
        }
        let Some(data) = self.player_settings.combat.clone() else {
            return;
        };
        for (kind, amount) in harms {
            self.hurt_mob(&data, id, kind, amount);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_undead_take_no_poison_or_regeneration() {
        assert!(undead("zombie") && undead("zombified_piglin") && !undead("cow"));
        assert!(!affects("skeleton", Effect::Poison));
        assert!(!affects("zombie", Effect::Regeneration));
        assert!(affects("zombie", Effect::Slowness) && affects("cow", Effect::Poison));
    }
}
