//! What mobs hold and wear: it is shown to players, protects, drops on death and is taken
//! from the ground ([ADR-0504](../../../../docs/adr/ADR-0504-the-gear-of-a-mob.md)).

mod carry;
mod drops;
mod pickup;

use crate::kernel::combat::{Equipment, armed_damage};
use crate::kernel::entities::Entity;
use crate::kernel::entities::saving::is_mob;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::EquipmentSlot;
use crate::model::item::{GEAR_SLOTS, Gear, ItemStack, index_of};
use orewyn_shared::world::mobs::GearSlot;

impl State {
    /// The gear that the NBT of an entity of type `kind` gives it.
    pub(crate) fn gear_of(&self, kind: &str, nbt: &[u8]) -> Option<Box<Gear>> {
        if nbt.is_empty() || !is_mob(kind) {
            return None;
        }
        let items = &self.player_settings.items;
        items.format.as_ref()?.gear(&items.table, nbt).map(Box::new)
    }

    /// Writes the gear of `e` into `nbt`, which is saved with it.
    pub(crate) fn write_gear(&self, e: &Entity, nbt: &mut Vec<u8>) {
        if let (Some(gear), Some(format)) = (&e.gear, &self.player_settings.items.format) {
            *nbt = format.with_gear(nbt, gear);
        }
    }

    /// Puts `items` on a mob that has nothing in those slots, and shows it.
    pub(crate) fn arm(&mut self, id: EntityId, items: &[&str]) {
        let table = &self.player_settings.items.table;
        let stacks: Vec<ItemStack> = items
            .iter()
            .filter_map(|name| ItemStack::new(table.get(name)?, 1))
            .collect();
        for stack in stacks {
            self.made_flow(&stack, crate::kernel::item_flow::Cause::Loot);
            let slot = crate::model::item::slot_for(stack.kind.equip);
            self.set_gear(id, slot, Some(stack));
        }
    }

    /// Changes one slot of a mob, and shows it.
    pub(crate) fn set_gear(&mut self, id: EntityId, slot: EquipmentSlot, stack: Option<ItemStack>) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        e.gear.get_or_insert_default().items[index_of(slot)].clone_from(&stack);
        self.show_gear(id, slot, stack);
    }

    /// The damage of a hit by the mob `id`, whose type does `base`, with what it holds.
    pub(super) fn armed(&self, id: EntityId, base: f32) -> f32 {
        let mob = self.entities.all.get(&id);
        let gear = mob.and_then(|e| e.gear.as_deref());
        let held = gear.and_then(|g| g.get(EquipmentSlot::MainHand));
        let data = self.player_settings.combat.as_ref();
        let sharpness: f32 = held.zip(data).map_or(0.0, |(stack, data)| {
            let on = self.enchantments_of(stack).into_iter();
            on.map(|e| data.enchantments.damage(e, false, false, false))
                .sum()
        });
        let held = held.map(|s| s.kind.name.as_str());
        let Some(changed) = mob.map(Entity::changes) else {
            return armed_damage(base, held) + sharpness;
        };
        #[expect(clippy::cast_possible_truncation, reason = "0 to 2048")]
        let own = changed.base("attack_damage", base.into()) as f32;
        let physical = f64::from(armed_damage(own, held));
        #[expect(clippy::cast_possible_truncation, reason = "0 to 2048")]
        let physical = changed.modified("attack_damage", physical) as f32;
        physical + sharpness
    }

    /// What the armour of a mob adds up to.
    pub(crate) fn mob_protection(&self, e: &Entity) -> Equipment {
        self.protection(|slot| e.gear.as_deref().and_then(|g| g.get(slot)))
    }

    /// What is in each slot of a mob.
    pub(crate) fn gear_slots(&self, id: EntityId) -> [Option<ItemStack>; GEAR_SLOTS.len()] {
        let gear = self.entities.all.get(&id).and_then(|e| e.gear.as_deref());
        gear.map(|g| g.items.clone()).unwrap_or_default()
    }
}

/// The slot of the gear that the rules of a mob name.
pub(super) const fn equipment(slot: GearSlot) -> EquipmentSlot {
    match slot {
        GearSlot::MainHand => EquipmentSlot::MainHand,
        GearSlot::OffHand => EquipmentSlot::OffHand,
        GearSlot::Feet => EquipmentSlot::Feet,
        GearSlot::Legs => EquipmentSlot::Legs,
        GearSlot::Chest => EquipmentSlot::Chest,
        GearSlot::Head => EquipmentSlot::Head,
        GearSlot::Body => EquipmentSlot::Body,
        GearSlot::Saddle => EquipmentSlot::Saddle,
    }
}
