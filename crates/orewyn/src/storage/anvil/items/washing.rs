//! What a cauldron reads of an item's components, and what it takes off them.

use crate::wire::{Encode, Nbt, NbtCompound, NbtList};
use orewyn_shared::world::behaviour::{ItemEdit, ItemFacts};

use super::decode;

const DYED_COLOR: &str = "minecraft:dyed_color";
const PATTERNS: &str = "minecraft:banner_patterns";
const POTION: &str = "minecraft:potion_contents";
const WATER: &str = "minecraft:water";

fn layers(components: &NbtCompound) -> &[Nbt] {
    match components.get(PATTERNS) {
        Some(Nbt::List(layers)) => layers.items(),
        _ => &[],
    }
}

pub(super) fn facts(components: &[u8]) -> ItemFacts {
    let components = decode(components);
    // Vanilla's codec also reads a potion written as its name alone.
    let potion = components.get(POTION).and_then(|p| match p {
        Nbt::Compound(c) => c.get("potion").and_then(Nbt::as_str),
        other => other.as_str(),
    });
    ItemFacts {
        water_potion: potion == Some(WATER),
        dyed: components.get(DYED_COLOR).is_some(),
        patterned: !layers(&components).is_empty(),
        ..ItemFacts::default()
    }
}

/// The components after `edit`.
pub(super) fn edited(components: &[u8], edit: &ItemEdit) -> Vec<u8> {
    let mut all = decode(components);
    match edit {
        ItemEdit::Undye => {
            all.remove(DYED_COLOR);
        }
        ItemEdit::PopPattern => {
            let mut left = layers(&all).to_vec();
            left.pop();
            if left.is_empty() {
                all.remove(PATTERNS);
            } else {
                all.insert(PATTERNS, Nbt::List(NbtList::new(left).unwrap_or_default()));
            }
        }
        ItemEdit::Transmute(_) => {}
        ItemEdit::WaterBottle => {
            let water = NbtCompound::new().with("potion", Nbt::String(WATER.to_owned()));
            all = NbtCompound::new().with(POTION, Nbt::Compound(water));
        }
    }
    let mut out = Vec::new();
    if all.iter().next().is_some() {
        all.encode(&mut out);
    }
    out
}
