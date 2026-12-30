//! What a cauldron reads of an item's components, and what it takes off them.

use crate::tag::{bytes_or_none, list};
use crate::wire::{Nbt, NbtCompound};
use orewyn_shared::world::behaviour::{ItemEdit, ItemFacts, Pos};

use super::decode;

const DYED_COLOR: &str = "minecraft:dyed_color";
const PATTERNS: &str = "minecraft:banner_patterns";
const POTION: &str = "minecraft:potion_contents";
const WATER: &str = "minecraft:water";
const DEBUG_STATE: &str = "minecraft:debug_stick_state";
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

/// The property of `block` that a debug stick with these components changes, if it chose one.
pub(super) fn debug_property(components: &[u8], block: &str) -> Option<String> {
    let components = decode(components);
    let chosen = components.get(DEBUG_STATE)?.as_compound()?;
    Some(chosen.get(block)?.as_str()?.to_owned())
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
                all.insert(PATTERNS, list(left));
            }
        }
        ItemEdit::Transmute(_) => {}
        ItemEdit::DebugProperty { block, property } => {
            let chosen = all.get(DEBUG_STATE).and_then(Nbt::as_compound);
            let mut chosen = chosen.cloned().unwrap_or_else(NbtCompound::new);
            chosen.insert(block.as_str(), Nbt::String(property.clone()));
            all.insert(DEBUG_STATE, Nbt::Compound(chosen));
        }
        ItemEdit::Lodestone(target) => {
            all.insert(TRACKER, Nbt::Compound(tracker(target.as_ref())));
        }
        ItemEdit::WaterBottle => {
            let water = NbtCompound::new().with("potion", Nbt::String(WATER.to_owned()));
            all = NbtCompound::new().with(POTION, Nbt::Compound(water));
        }
    }
    bytes_or_none(&all)
}
