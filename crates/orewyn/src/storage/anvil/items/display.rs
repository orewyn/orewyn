//! How the blocks that show their items keep them: a decorated pot names its one `item`, and a
//! chiseled bookshelf remembers the slot that changed last.

use crate::model::item::{ContainerData, ItemTable};
use crate::wire::{Nbt, NbtCompound};

use super::{int, read_slots, read_stack, write_slots, write_stack};

const POT: &str = "minecraft:decorated_pot";
const BOOKSHELF: &str = "minecraft:chiseled_bookshelf";
const LAST: &str = "last_interacted_slot";

/// The stacks of a block entity, by slot.
pub(super) fn read_items(
    table: &ItemTable,
    c: &NbtCompound,
) -> Vec<(u8, crate::model::item::ItemStack)> {
    match c.get("item") {
        Some(Nbt::Compound(item)) if c.get("id").and_then(Nbt::as_str) == Some(POT) => {
            let stack = read_stack(table, item);
            stack.map(|s| (0, s)).into_iter().collect()
        }
        _ => read_slots(table, c.get("Items")),
    }
}

pub(super) fn write_items(c: &mut NbtCompound, block_entity: &str, data: &ContainerData) {
    if block_entity == POT {
        if let Some((_, stack)) = data.items.first() {
            c.insert("item", Nbt::Compound(write_stack(stack)));
        } else {
            c.remove("item");
        }
        return;
    }
    if block_entity == BOOKSHELF
        && let Some(slot) = changed_slot(c, data)
    {
        c.insert(LAST, Nbt::Int(slot.into()));
    }
    let items = data.items.iter().map(|(slot, stack)| (*slot, stack));
    c.insert("Items", write_slots(items));
}

/// The slot that holds a book and did not, or the other way round.
fn changed_slot(old: &NbtCompound, data: &ContainerData) -> Option<u8> {
    let had: Vec<u8> = slot_numbers(old);
    let has = |slot: &u8| data.items.iter().any(|(s, _)| s == slot);
    (0..6).find(|slot| had.contains(slot) != has(slot))
}

fn slot_numbers(c: &NbtCompound) -> Vec<u8> {
    let Some(Nbt::List(entries)) = c.get("Items") else {
        return Vec::new();
    };
    let slot = |entry: &Nbt| match entry {
        Nbt::Compound(c) => u8::try_from(int(c.get("Slot"))?).ok(),
        _ => None,
    };
    entries.items().iter().filter_map(slot).collect()
}

pub(super) fn last_slot(c: &NbtCompound) -> u8 {
    let slot = int(c.get(LAST)).and_then(|s| u8::try_from(s).ok());
    slot.map_or(0, |s| s.saturating_add(1))
}

/// The sherds of a pot, with a brick for each side that has none.
pub(super) fn sherds(c: &NbtCompound) -> Vec<String> {
    let names: Vec<&str> = match c.get("sherds") {
        Some(Nbt::List(list)) => list.items().iter().filter_map(Nbt::as_str).collect(),
        _ => Vec::new(),
    };
    let brick = std::iter::repeat("minecraft:brick");
    let all = names.into_iter().chain(brick).take(4);
    all.map(str::to_owned).collect()
}
