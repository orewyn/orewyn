//! The items inside an item: `container` (a shulker box), `bundle_contents`,
//! `charged_projectiles` (a crossbow) and `sulfur_cube_content` (a cube's bucket).

use crate::model::item::{ItemStack, ItemTable};
use crate::tag::bytes_or_none;
use crate::wire::{Nbt, NbtCompound};

use super::appearance::bucket::CONTENT;
use super::crossbow::{CHARGED, INTANGIBLE};
use super::held::CONTAINER;
use super::stack::read_stack;

const BUNDLE: &str = "minecraft:bundle_contents";

pub(super) fn contents(table: &ItemTable, mut bytes: &[u8]) -> Option<(Vec<u8>, Vec<ItemStack>)> {
    if bytes.is_empty() {
        return None;
    }
    let components = NbtCompound::decode_stored(&mut bytes).ok()?;
    let mut own = NbtCompound::new();
    let mut inside = Vec::new();
    let mut holds = false;
    for (key, value) in components.iter() {
        if let (CONTENT, Some(stack)) = (key, value.as_compound()) {
            holds = true;
            inside.extend(read_stack(table, stack));
            continue;
        }
        let list = match value {
            Nbt::List(list) if [CONTAINER, BUNDLE, CHARGED].contains(&key) => list,
            _ => {
                own.insert(key, value.clone());
                continue;
            }
        };
        holds = true;
        for entry in list.items().iter().filter_map(Nbt::as_compound) {
            // A container keeps each stack beside its slot.
            let stack = entry.get("item").and_then(Nbt::as_compound);
            let stack = stack.unwrap_or(entry);
            let free = stack.get("components").and_then(Nbt::as_compound);
            if free.is_none_or(|c| c.get(INTANGIBLE).is_none()) {
                inside.extend(read_stack(table, stack));
            }
        }
    }
    holds.then(|| (bytes_or_none(&own), inside))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::item::ItemKind;
    use crate::wire::{NbtList, encode_to_vec};

    fn entry(id: &str, free: bool) -> NbtCompound {
        let stack = NbtCompound::new()
            .with("id", Nbt::String(id.into()))
            .with("count", Nbt::Int(2));
        if !free {
            return stack;
        }
        let mark = NbtCompound::new().with(INTANGIBLE, Nbt::Compound(NbtCompound::new()));
        stack.with("components", Nbt::Compound(mark))
    }

    fn inside(key: &str, entries: Vec<NbtCompound>) -> Option<(Vec<u8>, Vec<ItemStack>)> {
        let table = ItemTable::new([ItemKind::plain("minecraft:stone", 1, 64)]);
        let entries = entries.into_iter().map(Nbt::Compound).collect();
        let list = Nbt::List(NbtList::new(entries).unwrap_or_default());
        contents(&table, &encode_to_vec(&NbtCompound::new().with(key, list)))
    }

    #[test]
    fn the_block_in_the_bucket_of_a_sulfur_cube_is_read() {
        let table = ItemTable::new([ItemKind::plain("minecraft:stone", 1, 64)]);
        let block = Nbt::Compound(entry("minecraft:stone", false));
        let bytes = encode_to_vec(&NbtCompound::new().with(CONTENT, block));
        let (own, stacks) = contents(&table, &bytes).unwrap_or_default();
        assert_eq!(own, Vec::<u8>::new());
        assert_eq!(stacks.first().map(|s| s.count), Some(2));
    }

    #[test]
    fn the_items_of_a_box_a_bundle_and_a_crossbow_are_read() {
        let slot = NbtCompound::new()
            .with("slot", Nbt::Int(0))
            .with("item", Nbt::Compound(entry("minecraft:stone", false)));
        for (key, entries) in [
            (CONTAINER, vec![slot]),
            (BUNDLE, vec![entry("minecraft:stone", false)]),
            // A shot with Multishot keeps two copies that nobody gets back.
            (
                CHARGED,
                vec![
                    entry("minecraft:stone", false),
                    entry("minecraft:stone", true),
                ],
            ),
        ] {
            let (own, stacks) = inside(key, entries).unwrap_or_default();
            assert_eq!(own, Vec::<u8>::new(), "{key}");
            assert_eq!(stacks.len(), 1, "{key}");
            assert_eq!(stacks.first().map(|s| s.count), Some(2), "{key}");
        }
    }
}
