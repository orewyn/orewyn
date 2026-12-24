//! How the blocks that show their items keep them: a decorated pot names its one `item`, a
//! jukebox its `RecordItem` and how long it has played, and a chiseled bookshelf remembers the
//! slot that changed last.

use crate::model::item::{ContainerData, ItemTable};
use crate::wire::{Nbt, NbtCompound};

use super::{int, read_slots, read_stack, write_slots, write_stack};

const POT: &str = "minecraft:decorated_pot";
const BOOKSHELF: &str = "minecraft:chiseled_bookshelf";
const LAST: &str = "last_interacted_slot";
const JUKEBOX: &str = "minecraft:jukebox";
const RECORD: &str = "RecordItem";
const PLAYED: &str = "ticks_since_song_started";
const LECTERN: &str = "minecraft:lectern";
const PAGE: &str = "Page";

/// The key of the one stack of a block that holds one.
fn single(block_entity: &str) -> Option<&'static str> {
    match block_entity {
        POT => Some("item"),
        JUKEBOX => Some(RECORD),
        LECTERN => Some("Book"),
        _ => None,
    }
}

pub(super) fn read_page(c: &NbtCompound) -> i32 {
    int(c.get(PAGE))
        .and_then(|p| i32::try_from(p).ok())
        .unwrap_or(0)
}

/// As vanilla, a lectern keeps its page only while it holds a book.
pub(super) fn write_page(c: &mut NbtCompound, block_entity: &str, data: &ContainerData) {
    if block_entity != LECTERN {
        return;
    }
    if data.items.is_empty() {
        c.remove(PAGE);
    } else {
        c.insert(PAGE, Nbt::Int(data.page));
    }
}

pub(super) fn read_song_ticks(c: &NbtCompound) -> Option<u32> {
    match c.get(PLAYED) {
        Some(Nbt::Long(ticks)) => u32::try_from(*ticks).ok(),
        _ => None,
    }
}

pub(super) fn write_song_ticks(c: &mut NbtCompound, block_entity: &str, ticks: Option<u32>) {
    if block_entity != JUKEBOX {
        return;
    }
    match ticks {
        Some(ticks) => {
            c.insert(PLAYED, Nbt::Long(ticks.into()));
        }
        None => {
            c.remove(PLAYED);
        }
    }
}

/// The stacks of a block entity, by slot.
pub(super) fn read_items(
    table: &ItemTable,
    c: &NbtCompound,
) -> Vec<(u8, crate::model::item::ItemStack)> {
    let id = c.get("id").and_then(Nbt::as_str);
    match id.and_then(single).and_then(|key| c.get(key)) {
        Some(Nbt::Compound(item)) => {
            let stack = read_stack(table, item);
            stack.map(|s| (0, s)).into_iter().collect()
        }
        _ => read_slots(table, c.get("Items")),
    }
}

pub(super) fn write_items(c: &mut NbtCompound, block_entity: &str, data: &ContainerData) {
    if let Some(key) = single(block_entity) {
        if let Some((_, stack)) = data.items.first() {
            c.insert(key, Nbt::Compound(write_stack(stack)));
        } else {
            c.remove(key);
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
