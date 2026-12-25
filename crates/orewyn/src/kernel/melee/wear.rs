//! What a hit costs the weapon of the attacker, and the shield and the armour of the one it
//! lands on, as vanilla's `postHurtEnemy`, `hurtBlockingItem`, `hurtArmor` and `hurtHelmet`.

use crate::model::{EquipmentSlot, GameMode, Hand};

use crate::kernel::combat::{self, CombatData, DamageTag, PendingHit};
use crate::kernel::inventory::HOTBAR;
use crate::kernel::inventory::enchantments::ARMOR;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::blow::{Blow, Swung};

/// The part of the damage that a helmet lets through of what it is made to stop.
const HELMET_KEEPS: f32 = 0.75;

impl State {
    /// The tick since which a shield is up. One that broke or left the hand blocks nothing.
    pub(super) fn raised_shield(&mut self, player: EntityId) -> Option<u64> {
        let (since, hand) = self.fighter(player).raised?;
        let item = self.item_in(player, slot_of(hand));
        (item.as_deref() == Some("minecraft:shield")).then_some(since)
    }

    /// What `attacker` swings, when it is something that a hit wears.
    pub(super) fn wielded(&mut self, attacker: EntityId, held: Option<&str>) -> Option<Swung> {
        let item = held?;
        let wear = combat::weapon(item)?.wear;
        Some(Swung {
            hotbar: self.inventory(attacker).selected,
            item: item.to_owned(),
            wear,
        })
    }

    /// Takes the durability that a hit which counted costs the weapon.
    pub(in crate::kernel) fn wear_weapon(&mut self, blow: &Blow) {
        let (Some(attacker), Some(swung)) = (blow.attacker, &blow.weapon) else {
            return;
        };
        if self.mode_of(attacker) == GameMode::Creative {
            return;
        }
        let at = HOTBAR + usize::from(swung.hotbar);
        let there = self.inventory(attacker).own.get(at).cloned().flatten();
        // ponytail: a weapon moved in the tick that plugins decide is not worn. Upgrade
        // path: find the stack, as `apply_wear` does.
        if there.is_some_and(|s| s.kind.name == swung.item) {
            self.wear_shown(attacker, at, swung.wear);
        }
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
        self.wear_shown(player, at, cost);
    }

    /// Costs the item at a place of the inventory durability, and shows it.
    fn wear_shown(&mut self, player: EntityId, at: usize, cost: u32) {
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
