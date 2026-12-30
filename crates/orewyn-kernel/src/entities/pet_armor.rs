//! The armour that the owner of a tamed mob of a provider puts on it, repairs, takes off
//! with shears and that takes the hits for it
//! ([ADR-2593](../../../../docs/adr/ADR-2593-the-armour-of-a-pet-is-a-rule.md),
//! [ADR-3028](../../../../docs/adr/ADR-3028-the-owner-shears-the-armour-off-a-pet.md)).

use super::handwork::SHEARS;
use super::sizes::living_size;
use super::using::Used;
use crate::kernel::combat::{CombatData, DamageTag, PendingHit};
use crate::kernel::entity_acts::SHEAR;
use crate::kernel::item_flow::Cause;
use crate::kernel::melee::Blow;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{EquipmentSlot, GameMode, Hand, SoundCategory};
use orewyn_shared::world::mobs::BodyArmor;

impl State {
    /// The owner of the tamed mob `target` puts its armour on it, repairs the armour that it
    /// wears or takes it off, with what is in the hand. Returns whether they did.
    pub(super) fn armor_pet(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        let Some(used) = self.used_on_mob(player, target, hand, queued) else {
            return false;
        };
        let Some((slot, item)) = used.held.clone() else {
            return false;
        };
        let Some(armor) = self.mob_rules(&used.world, used.kind).armor else {
            return false;
        };
        let uuid = self.uuid_of(player).map(uuid::Uuid::into_bytes);
        let Some(e) = self.entities.all.get(&target) else {
            return false;
        };
        if e.life.is_baby() || e.tame.map(|t| t.owner) != uuid || uuid.is_none() {
            return false;
        }
        let worn = e.gear.as_deref().and_then(|g| g.get(EquipmentSlot::Body));
        if let Some(mut worn) = worn.cloned() {
            if item == SHEARS {
                return self.shear_armor((player, target), hand, &used, &armor, worn);
            }
            let repair = armor.repairs.iter().find(|r| r.item == item);
            let ours = armor.items.iter().any(|i| *i == worn.kind.name);
            let Some(repair) = repair.filter(|_| ours && worn.damage > 0) else {
                return false;
            };
            worn.damage = worn.damage.saturating_sub(u32::from(repair.durability));
            self.set_gear(target, EquipmentSlot::Body, Some(worn));
            if !repair.sound.is_empty() {
                let at = self.entities.all.get(&target).map(|e| e.position);
                if let Some(at) = at {
                    let neutral = SoundCategory::Neutral;
                    self.sound_near(&used.world, at, &repair.sound, neutral, (1.0, 1.0));
                }
            }
        } else {
            let stack = self.inventory(player).own.get(slot).cloned().flatten();
            let Some(stack) = stack.filter(|_| armor.items.contains(&item)) else {
                return false;
            };
            self.put_on(target, EquipmentSlot::Body, ItemStack { count: 1, ..stack });
        }
        if self.mode_of(player) != GameMode::Creative {
            self.use_up(player, slot, &item);
        }
        self.swing(player, hand);
        true
    }

    /// The owner takes the armour `worn` off the mob with the shears in the slot of `used`,
    /// as in vanilla: not while sneaking, and armour that binds only in creative mode.
    /// Plugins are asked as for every use of shears on a mob.
    fn shear_armor(
        &mut self,
        (player, target): (EntityId, EntityId),
        hand: Hand,
        used: &Used,
        armor: &BodyArmor,
        worn: ItemStack,
    ) -> bool {
        let Some(sound) = armor.shears_off.as_deref() else {
            return false;
        };
        let bound = self.binds(&worn) && self.mode_of(player) != GameMode::Creative;
        let sneaking = self.body(player).stance.sneaking;
        let ours = armor.items.iter().any(|i| *i == worn.kind.name);
        let (Some((slot, _)), true) = (&used.held, ours && !bound && !sneaking) else {
            return false;
        };
        let slot = *slot;
        let drops = vec![worn];
        let asked = self.ask_plugins(SHEAR, |st| {
            st.asking_shear(player, target, slot, drops.clone())
        });
        let Some(decided) = asked else {
            return true;
        };
        self.strip_armor(&used.world, target, decided.drops.unwrap_or(drops), sound);
        self.wear_used(player, slot, 1);
        self.swing(player, hand);
        true
    }

    /// Empties the body slot of the mob and drops `drops` from the top of it.
    fn strip_armor(&mut self, world: &str, id: EntityId, drops: Vec<ItemStack>, sound: &str) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let [x, y, z] = e.position;
        let height = e.kind.info().and_then(|k| living_size(k.name));
        let up = height.map_or(0.0, |s| f64::from(s.1));
        self.set_gear(id, EquipmentSlot::Body, None);
        if !sound.is_empty() {
            let by = SoundCategory::Player;
            self.sound_near(world, [x, y, z], sound, by, (1.0, 1.0));
        }
        for stack in drops {
            self.making(Cause::Loot, |st| {
                st.drop_from_entity(world, [x, y + up, z], stack);
            });
        }
    }

    /// Has the armour of the mob `id` take `hit` instead of its health, if it wears one that
    /// its rules name. One that the hit wears out is gone, and the rest of the hit with it.
    pub(crate) fn armor_takes(
        &mut self,
        id: EntityId,
        data: &CombatData,
        blow: &Blow,
        hit: &mut PendingHit,
    ) {
        let kind = data.damage_type(blow.source.kind);
        if hit.stages.damage <= 0.0 || kind.is_none_or(|k| k.has(DamageTag::BypassesBodyArmor)) {
            return;
        }
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let worn = e.gear.as_deref().and_then(|g| g.get(EquipmentSlot::Body));
        let Some(mut worn) = worn.filter(|w| w.kind.max_damage > 0).cloned() else {
            return;
        };
        let Some(name) = e.kind.info().map(|k| k.name) else {
            return;
        };
        let armor = self.mob_rules(e.world(), name).armor;
        if !armor.is_some_and(|a| a.items.iter().any(|i| *i == worn.kind.name)) {
            return;
        }
        worn.damage = worn.damage.saturating_add(cost_of(hit.stages.damage));
        let left = (worn.damage < worn.kind.max_damage).then_some(worn);
        self.set_gear(id, EquipmentSlot::Body, left);
        hit.stages.damage = 0.0;
    }
}

/// A point of durability for each point of damage, a started one too.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a positive float, rounded up as vanilla"
)]
fn cost_of(damage: f32) -> u32 {
    damage.ceil() as u32
}
