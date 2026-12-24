//! The inventory, the equipment and the ender chest of a player file.

use crate::model::SavedItems;
use crate::model::item::{ItemStack, ItemTable};
use crate::storage::anvil::items::{read_slots, read_stack, write_slots, write_stack};
use crate::wire::{Nbt, NbtCompound};

/// The equipment that vanilla keeps beside the inventory, with its slot in the player's window.
const EQUIPMENT: [(&str, u8); 5] = [
    ("head", 5),
    ("chest", 6),
    ("legs", 7),
    ("feet", 8),
    ("offhand", 45),
];

pub(super) fn read_items(root: &NbtCompound, table: &ItemTable) -> SavedItems {
    // Vanilla numbers the hotbar 0 to 8, which the window has at 36 to 44.
    let mut inventory: Vec<(u8, ItemStack)> = read_slots(table, root.get("Inventory"))
        .into_iter()
        .filter(|(slot, _)| *slot < 36)
        .map(|(slot, s)| (if slot < 9 { slot + 36 } else { slot }, s))
        .collect();
    if let Some(worn) = root.get("equipment").and_then(Nbt::as_compound) {
        inventory.extend(EQUIPMENT.iter().filter_map(|&(key, slot)| {
            let stack = worn.get(key).and_then(Nbt::as_compound)?;
            Some((slot, read_stack(table, stack)?))
        }));
    }
    inventory.sort_by_key(|s| s.0);
    let selected = match root.get("SelectedItemSlot") {
        Some(Nbt::Int(v)) => u8::try_from(*v).unwrap_or(0).min(8),
        _ => 0,
    };
    SavedItems {
        inventory,
        ender: read_slots(table, root.get("EnderItems")),
        selected,
    }
}

pub(super) fn write_items(root: &mut NbtCompound, items: &SavedItems) {
    let main = items
        .inventory
        .iter()
        .filter_map(|(slot, stack)| match slot {
            36..45 => Some((slot - 36, stack)),
            9..36 => Some((*slot, stack)),
            _ => None,
        });
    root.insert("Inventory", write_slots(main));
    let mut worn = root
        .get("equipment")
        .and_then(Nbt::as_compound)
        .cloned()
        .unwrap_or_default();
    let mut equipment = NbtCompound::new();
    // Keys that orewyn does not own, such as `body`, stay.
    for (key, value) in std::mem::take(&mut worn).iter() {
        if !EQUIPMENT.iter().any(|e| e.0 == key) {
            equipment.insert(key, value.clone());
        }
    }
    for (key, slot) in EQUIPMENT {
        if let Some((_, stack)) = items.inventory.iter().find(|s| s.0 == slot) {
            equipment.insert(key, Nbt::Compound(write_stack(stack)));
        }
    }
    root.insert("equipment", Nbt::Compound(equipment));
    let ender = items.ender.iter().map(|(slot, stack)| (*slot, stack));
    root.insert("EnderItems", write_slots(ender));
    root.insert("SelectedItemSlot", Nbt::Int(items.selected.into()));
}
