//! The slots of a mob: what it holds and wears, the inventory that a villager or a piglin
//! carries, and the chest of a donkey or a llama. Of an item entity: its stack.

use orewyn_shared::world::item_slots as number;

use super::SlotStack;
use crate::kernel::entities::outfit::CHEST_ITEM;
use crate::kernel::entities::saving::is_mob;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{GEAR_SLOTS, ItemStack};

const STAND: &str = "armor_stand";

/// The slot numbers of [`GEAR_SLOTS`], in its order.
const GEAR: [u8; GEAR_SLOTS.len()] = [
    number::MAIN_HAND,
    number::OFF_HAND,
    number::FEET,
    number::LEGS,
    number::CHEST,
    number::HEAD,
    number::BODY,
    number::SADDLE,
];

/// The size of the `Inventory` that vanilla saves of a mob of this type, which is a fact of
/// its format and not a behaviour.
fn inventory_size(kind: &str) -> u8 {
    match kind {
        "villager" | "wandering_trader" | "piglin" => 8,
        "pillager" => 5,
        "allay" => 1,
        _ => 0,
    }
}

/// `size` slots from `first` with what `held` has in them.
fn spread(first: u8, size: u8, held: &[(u8, ItemStack)]) -> impl Iterator<Item = SlotStack> {
    (0..size).map(move |at| {
        let stack = held.iter().find(|h| h.0 == at).map(|h| h.1.clone());
        (first + at, stack)
    })
}

/// `held` with `stack` in the place `at`.
fn replace(held: &mut Vec<(u8, ItemStack)>, at: u8, stack: Option<ItemStack>) {
    held.retain(|h| h.0 != at);
    held.extend(stack.map(|stack| (at, stack)));
    held.sort_by_key(|h| h.0);
}

impl State {
    fn mob_type(&self, mob: EntityId) -> Option<&'static str> {
        let kind = self.entities.all.get(&mob)?.kind.info()?.name;
        (is_mob(kind) || kind == STAND).then_some(kind)
    }

    /// A stand of the entity store, such as of `/summon`, keeps its equipment only in its
    /// NBT after a load. It is taken up, so that a change of one slot keeps the others.
    fn take_up_stand_gear(&mut self, stand: EntityId) {
        let items = &self.player_settings.items;
        let Some(e) = self
            .entities
            .all
            .get_mut(&stand)
            .filter(|e| e.gear.is_none())
        else {
            return;
        };
        let kept = e.kept.as_deref().zip(items.format.as_ref());
        e.gear = kept
            .and_then(|(k, f)| f.gear(&items.table, &k.nbt))
            .map(Box::new);
    }

    fn carried_by_mob(&self, mob: EntityId) -> Vec<(u8, ItemStack)> {
        let items = &self.player_settings.items;
        let kept = self.entities.all.get(&mob).and_then(|e| e.kept.as_deref());
        let found = items.format.as_ref().zip(kept);
        found.map_or_else(Vec::new, |(f, k)| f.carried_items(&items.table, &k.nbt))
    }

    /// The columns of 3 slots of the chest that `mob` has now.
    fn chest_slots(&self, mob: EntityId) -> u8 {
        let columns = self.has_chest(mob).then(|| self.chest_columns(mob));
        columns.unwrap_or_default().saturating_mul(3).min(15)
    }

    pub(super) fn mob_slots(&mut self, mob: EntityId) -> Option<Vec<SlotStack>> {
        let kind = self.mob_type(mob)?;
        // A stand has no body or saddle slot.
        let worn = if kind == STAND {
            self.take_up_stand_gear(mob);
            GEAR.len() - 2
        } else {
            GEAR.len()
        };
        let gear = GEAR.into_iter().zip(self.gear_slots(mob));
        let mut slots: Vec<SlotStack> = gear.take(worn).collect();
        let carried = self.carried_by_mob(mob);
        slots.extend(spread(number::VILLAGER_0, inventory_size(kind), &carried));
        if self.has_chest(mob) || self.chest_columns(mob) > 0 {
            let chest = self.has_chest(mob).then(|| self.chest_stack()).flatten();
            slots.push((number::HORSE_CHEST, chest));
        }
        let chest = self.chest_items(mob);
        slots.extend(spread(number::HORSE_0, self.chest_slots(mob), &chest));
        Some(slots)
    }

    fn chest_stack(&self) -> Option<ItemStack> {
        let chest = self.player_settings.items.table.get(CHEST_ITEM)?;
        ItemStack::new(chest, 1)
    }

    pub(super) fn set_mob_slot(
        &mut self,
        mob: EntityId,
        slot: u8,
        stack: Option<ItemStack>,
    ) -> Result<(), String> {
        // What a fallen mob drops is decided already.
        if self.fallen(mob) {
            return Err("the mob has fallen".to_owned());
        }
        if let Some(at) = GEAR.iter().position(|&n| n == slot) {
            self.set_gear(mob, GEAR_SLOTS[at], stack);
        } else if slot == number::HORSE_CHEST {
            self.set_mount_chest(mob, stack.as_ref())?;
        } else if let Some(at) = slot.checked_sub(number::HORSE_0) {
            let mut held = self.chest_items(mob);
            replace(&mut held, at, stack);
            self.set_chest_items(mob, &held);
        } else if let Some(at) = slot.checked_sub(number::VILLAGER_0) {
            let mut held = self.carried_by_mob(mob);
            replace(&mut held, at, stack);
            self.set_carried_by_mob(mob, &held);
        }
        self.show_mount_viewers(mob);
        Ok(())
    }

    fn set_carried_by_mob(&mut self, mob: EntityId, held: &[(u8, ItemStack)]) {
        let Some(format) = self.player_settings.items.format.clone() else {
            return;
        };
        if let Some(e) = self.entities.all.get_mut(&mob) {
            let kept = e.kept.get_or_insert_default();
            kept.nbt = format.with_carried_items(&kept.nbt, held);
        }
    }

    /// Puts a chest on a mount, or takes it away with what it holds, as vanilla's.
    fn set_mount_chest(&mut self, mob: EntityId, stack: Option<&ItemStack>) -> Result<(), String> {
        match stack {
            Some(stack) if stack.kind.name != CHEST_ITEM => {
                return Err("only a chest goes into `horse.chest`".to_owned());
            }
            Some(_) if !self.has_chest(mob) => {
                self.add_chest(mob);
            }
            None => self.remove_chest(mob),
            Some(_) => {}
        }
        Ok(())
    }

    pub(super) fn loose_slots(&self, id: EntityId) -> Option<Vec<SlotStack>> {
        let item = self.entities.all.get(&id)?.loose.as_ref()?.item()?;
        Some(vec![(number::CONTAINER_0, Some(item.clone()))])
    }
}
