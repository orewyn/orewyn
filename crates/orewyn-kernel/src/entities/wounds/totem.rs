//! The totem of undying in the hand of a mob.

use crate::kernel::combat::{DamageKind, Living};
use crate::kernel::death::{ANIMATION, EFFECTS, TOTEM};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Effect, EffectInstance, EquipmentSlot};

impl State {
    /// Whether the blow that left `living` as it is kills the mob `id`: not one that leaves
    /// it health, and not one that a totem saves it from.
    pub(super) fn mob_dies(&mut self, id: EntityId, living: &mut Living, kind: DamageKind) -> bool {
        living.is_dead() && !self.use_mob_totem(id, living, kind)
    }

    /// Takes a totem from a hand of the mob `id`, whom a blow left with no health in
    /// `living`, and keeps it alive as it would a player. Says whether it did.
    fn use_mob_totem(&mut self, id: EntityId, living: &mut Living, kind: DamageKind) -> bool {
        if !self.totem_protects(kind) {
            return false;
        }
        let Some(e) = self.entities.all.get(&id) else {
            return false;
        };
        let holds = |&slot: &EquipmentSlot| {
            let held = e.gear.as_deref().and_then(|g| g.get(slot));
            held.is_some_and(|s| s.kind.name == TOTEM)
        };
        let hands = [EquipmentSlot::MainHand, EquipmentSlot::OffHand];
        let Some((slot, name)) = hands
            .into_iter()
            .find(holds)
            .zip(e.kind.info().map(|k| k.name))
        else {
            return false;
        };
        let world = e.world().clone();
        self.mob_consume(id, slot);
        living.health = 1.0;
        let had: Vec<Effect> = living.effects.iter().map(|e| e.effect).collect();
        for effect in had {
            living.remove_effect(effect);
        }
        for (effect, amplifier, ticks) in EFFECTS {
            // The undead take no regeneration.
            if self.affects(name, effect) {
                living.add_effect(EffectInstance::new(effect, amplifier, ticks));
            }
        }
        self.tracking.status(world, id, ANIMATION);
        true
    }
}
