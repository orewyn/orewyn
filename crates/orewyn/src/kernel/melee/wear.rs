//! What a hit costs the shield and the armour of the one it lands on, as vanilla's
//! `hurtBlockingItem`, `hurtArmor` and `hurtHelmet`.

use crate::model::{EquipmentSlot, Hand};

use crate::kernel::combat::{self, CombatData, DamageTag, PendingHit};
use crate::kernel::inventory::enchantments::ARMOR;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::hurt::Blow;

/// The part of the damage that a helmet lets through of what it is made to stop.
const HELMET_KEEPS: f32 = 0.75;

impl State {
    /// The tick since which a shield is up. One that broke or left the hand blocks nothing.
    pub(super) fn raised_shield(&mut self, player: EntityId) -> Option<u64> {
        let (since, hand) = self.fighter(player).raised?;
        let item = self.item_in(player, slot_of(hand));
        (item.as_deref() == Some("minecraft:shield")).then_some(since)
    }

    /// Takes the durability that a hit which landed costs its target.
    pub(super) fn wear_gear(&mut self, data: &CombatData, blow: &Blow, hit: &PendingHit) {
        let player = blow.target;
        if let Some(cost) = hit.shield.map(|s| s.item_damage).filter(|c| *c > 0)
            && let Some((_, hand)) = self.fighter(player).raised
        {
            self.wear_worn(player, slot_of(hand), cost);
        }
        let Some(kind) = data.damage_type(blow.source.kind) else {
            return;
        };
        let damage = hit.stages.damage;
        if damage <= 0.0 {
            return;
        }
        // A helmet that softened the hit has also taken it for itself.
        if kind.has(DamageTag::DamagesHelmet) {
            let cost = cost_of(damage / HELMET_KEEPS);
            self.wear_worn(player, EquipmentSlot::Head, cost);
        }
        if kind.has(DamageTag::BypassesArmor) {
            return;
        }
        for slot in ARMOR {
            let Some(name) = self.item_in(player, slot) else {
                continue;
            };
            // Netherite does not burn.
            let spared = kind.has(DamageTag::IsFire) && name.starts_with("minecraft:netherite_");
            if combat::armor(&name).is_some() && !spared {
                self.wear_worn(player, slot, cost_of(damage));
            }
        }
    }

    /// Costs the item in a slot of the body durability, and shows the player what is left.
    pub(super) fn wear_worn(&mut self, player: EntityId, slot: EquipmentSlot, cost: u32) {
        let at = self.inventory(player).index_of(slot);
        let before = self.inventory(player).own.get(at).cloned();
        self.wear_slot(player, at, cost);
        if self.inventory(player).own.get(at).cloned() != before {
            self.show_window(player);
        }
    }
}

fn slot_of(hand: Hand) -> EquipmentSlot {
    match hand {
        Hand::Main => EquipmentSlot::MainHand,
        Hand::Off => EquipmentSlot::OffHand,
    }
}

/// A quarter of the damage, and at least one point.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "floor of a non-negative float, as vanilla"
)]
fn cost_of(damage: f32) -> u32 {
    (damage / 4.0).max(1.0) as u32
}
