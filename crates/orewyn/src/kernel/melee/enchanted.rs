//! The enchantments that a fight reads off the held and worn items, and what they do
//! after a hit: fire aspect sets the victim alight, thorns hurts the attacker back.

use orewyn_shared::world::ticks::TickRandom;

use crate::model::EquipmentSlot;

use crate::kernel::combat::{Cause, Enchant, Enchantment, Source};
use crate::kernel::partition::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::hurt::Blow;

/// The slots that armour is worn in.
pub(super) const ARMOR: [EquipmentSlot; 4] = [
    EquipmentSlot::Head,
    EquipmentSlot::Chest,
    EquipmentSlot::Legs,
    EquipmentSlot::Feet,
];

/// The part of a burning time that each level of fire protection takes away.
const FIRE_PROTECTION_PER_LEVEL: f32 = 0.15;

impl State {
    /// The enchantments of the item in one slot that a fight reads.
    pub(super) fn enchantments_in(
        &self,
        player: EntityId,
        slot: EquipmentSlot,
    ) -> Vec<Enchantment> {
        let inventory = self.inventories.players.get(&player);
        let item = inventory.and_then(|i| i.shown(slot));
        let (Some(item), Some(format)) = (item, &self.inventories.data.format) else {
            return Vec::new();
        };
        let all = format.enchantments(&item.components).into_iter();
        all.filter_map(|(id, level)| Enchantment::named(&id, level))
            .collect()
    }

    fn worn_enchantments(&self, player: EntityId) -> impl Iterator<Item = Enchantment> {
        ARMOR
            .into_iter()
            .flat_map(move |slot| self.enchantments_in(player, slot))
    }

    /// What the enchantments of both do after a blow that hurt.
    pub(super) fn after_hit(&mut self, blow: &Blow) {
        let (Some(attacker), Some(data)) = (blow.attacker, self.player_settings.combat.clone())
        else {
            return;
        };
        let kind = data.damage_type(blow.source.kind).map(|k| k.name.as_str());
        let direct = kind == Some("player_attack");
        // An arrow returns thorns too; nothing else that hurts is an attack.
        if !direct && kind != Some("arrow") {
            return;
        }
        if direct {
            let seconds: f32 = self
                .enchantments_in(attacker, EquipmentSlot::MainHand)
                .into_iter()
                .map(|e| data.enchantments.ignite_seconds(e))
                .sum();
            self.ignite(blow.target, seconds);
        }
        let worn: Vec<Enchantment> = self.worn_enchantments(blow.target).collect();
        let (Some(from), Some(thorns)) = (
            self.parts.positions.get(&blow.target).map(Position::block),
            data.kind("thorns"),
        ) else {
            return;
        };
        for (piece, on) in (0_u64..).zip(worn) {
            let Some((chance, (least, most))) = data.enchantments.thorns(on) else {
                continue;
            };
            let mut random = TickRandom::new(&[self.tick, attacker.0, blow.target.0, piece]);
            if unit(&mut random) >= chance {
                continue;
            }
            let damage = least + unit(&mut random) * (most - least);
            let source = Source {
                cause: Cause::Player,
                position: Some(from),
                ..Source::environment(thorns)
            };
            let mut back = Blow::new(attacker, source, damage);
            back.attacker = Some(blow.target);
            self.strike(back);
        }
    }

    /// Sets a player alight for `seconds`, shortened by fire protection. A longer fire
    /// stays.
    fn ignite(&mut self, player: EntityId, seconds: f32) {
        if seconds <= 0.0 {
            return;
        }
        let protected: f32 = self
            .worn_enchantments(player)
            .filter(|e| e.kind == Enchant::FireProtection)
            .map(|e| f32::from(e.level) * FIRE_PROTECTION_PER_LEVEL)
            .sum();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a few hundred ticks at most"
        )]
        let ticks = (seconds * 20.0 * (1.0 - protected).max(0.0)).ceil() as i32;
        let exposure = self.exposure(player);
        exposure.fire = exposure.fire.max(ticks);
    }
}

/// A float in `0..1`.
#[expect(clippy::cast_precision_loss, reason = "24 bits fit a float")]
fn unit(random: &mut TickRandom) -> f32 {
    (random.next_u64() >> 40) as f32 / (1_u32 << 24) as f32
}
