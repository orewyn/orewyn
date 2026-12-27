//! What a cauldron reads of an item's components, and what it takes off them.

use crate::wire::{Encode, Nbt, NbtCompound, NbtList};
use orewyn_shared::world::behaviour::{ItemEdit, ItemFacts, Pos};

use super::decode;

const DYED_COLOR: &str = "minecraft:dyed_color";
const PATTERNS: &str = "minecraft:banner_patterns";
const POTION: &str = "minecraft:potion_contents";
const WATER: &str = "minecraft:water";
const TRACKER: &str = "minecraft:lodestone_tracker";

fn tracker(target: Option<&(String, Pos)>) -> NbtCompound {
    let tracker = NbtCompound::new().with("tracked", Nbt::Byte(1));
    let Some((dimension, pos)) = target else {
        return tracker;
    };
    let target = NbtCompound::new()
        .with("dimension", Nbt::String(dimension.clone()))
        .with("pos", Nbt::IntArray(pos.to_vec()));
    tracker.with("target", Nbt::Compound(target))
}

/// The lodestone that a tracked compass points at.
pub(super) fn lodestone(components: &[u8]) -> Option<(String, Pos)> {
    let components = decode(components);
    let tracker = components.get(TRACKER)?.as_compound()?;
    if tracker.get("tracked") == Some(&Nbt::Byte(0)) {
        return None;
    }
    let target = tracker.get("target")?.as_compound()?;
    let Some(Nbt::IntArray(pos)) = target.get("pos") else {
        return None;
    };
    let dimension = target.get("dimension")?.as_str()?.to_owned();
    Some((dimension, pos.as_slice().try_into().ok()?))
}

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
        ItemEdit::Lodestone(target) => {
            all.insert(TRACKER, Nbt::Compound(tracker(target.as_ref())));
        }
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
