//! What of its gear a mob drops on death, as `Mob.dropCustomDeathLoot` of 26.4.1.

use orewyn_shared::world::ticks::TickRandom;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::EquipmentSlot;
use crate::model::item::{GEAR_SLOTS, ItemStack, index_of};

const SALT: u64 = 0x6765_6172;
/// What one level of looting on the killer's weapon adds to each chance.
const LOOTING: f32 = 0.01;

impl State {
    /// The gear that the mob that just died drops, with its slot. `credited` says whether a player hurt it
    /// a moment ago, and `baby` that only monsters drop what they carry when they are.
    pub(crate) fn gear_drops(
        &mut self,
        id: EntityId,
        killer: Option<EntityId>,
        credited: bool,
        baby: bool,
    ) -> Vec<(EquipmentSlot, ItemStack)> {
        let mut out = Vec::new();
        let Some(e) = self.entities.all.get(&id) else {
            return out;
        };
        let (Some(gear), Some(kind)) = (e.gear.clone(), e.kind.info()) else {
            return out;
        };
        let world = e.world().clone();
        let spawning = self
            .chunks
            .get(&world)
            .and_then(|c| c.providers.spawning.as_ref());
        if baby && !spawning.is_some_and(|s| s.monster(kind.name)) {
            return out;
        }
        let looting = killer.map_or(0.0, |k| f32::from(self.looting_of(k)) * LOOTING);
        let mut random = TickRandom::new(&[self.tick, SALT, id.0]);
        for slot in GEAR_SLOTS {
            let index = index_of(slot);
            let Some(mut stack) = gear.items[index].clone() else {
                continue;
            };
            let chance = gear.chances[index];
            // No looting makes a piece drop that never does.
            if chance <= 0.0 {
                continue;
            }
            // A chance over 1 marks what drops whole, whoever killed it.
            let whole = chance > 1.0;
            let drops = (credited || whole) && unit(&mut random) < chance + looting;
            if !drops || self.vanishes(&stack) {
                continue;
            }
            if !whole {
                wear_out(&mut stack, &mut random);
            }
            out.push((slot, stack));
        }
        out
    }

    /// The level of looting on what `player` holds.
    fn looting_of(&self, player: EntityId) -> u8 {
        let inventory = self.inventories.players.get(&player);
        let held = inventory.and_then(|i| i.shown(EquipmentSlot::MainHand));
        let format = self.inventories.data.format.as_ref();
        let (Some(held), Some(format)) = (held, format) else {
            return 0;
        };
        let level = format
            .enchantments(&held.components)
            .into_iter()
            .find(|(id, _)| id == "minecraft:looting");
        level.map_or(0, |(_, level)| u8::try_from(level).unwrap_or(u8::MAX))
    }
}

/// Damages a dropped piece at random, so that it keeps at least a point of durability.
fn wear_out(stack: &mut ItemStack, random: &mut TickRandom) {
    let max = stack.kind.max_damage;
    if max == 0 {
        return;
    }
    let spread = max.saturating_sub(3).max(1);
    let first = random.next_below(spread);
    let left = 1 + random.next_below(first + 1);
    stack.damage = max.saturating_sub(left);
}

/// A number from 0 to 1.
#[expect(clippy::cast_precision_loss, reason = "24 bits fit")]
fn unit(random: &mut TickRandom) -> f32 {
    (random.next_u64() >> 40) as f32 / (1_u32 << 24) as f32
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests fail loudly")]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::model::item::ItemKind;

    #[test]
    fn a_dropped_piece_is_worn_but_not_broken() {
        let kind = Arc::new(ItemKind {
            max_damage: 165,
            ..ItemKind::plain("minecraft:iron_helmet", 1, 1)
        });
        for seed in 0..200 {
            let mut stack = ItemStack::new(&kind, 1).unwrap();
            wear_out(&mut stack, &mut TickRandom::new(&[seed]));
            assert!(stack.damage < 165, "{}", stack.damage);
        }
    }
}
