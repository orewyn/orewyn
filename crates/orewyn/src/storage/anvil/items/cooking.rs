//! The keys of furnaces and campfires: how far the food is and what a furnace owes.

use std::collections::BTreeMap;

use crate::model::item::{CAMPFIRE_SLOTS, ContainerData, CookingSlot};
use crate::wire::{Nbt, NbtCompound};

use super::int;

/// The keys of a furnace's timers, in the order of its fields.
pub(super) const TIMERS: [&str; 4] = [
    "lit_time_remaining",
    "lit_total_time",
    "cooking_time_spent",
    "cooking_total_time",
];

/// The keys of a campfire: how long each place has cooked, and how long it has to.
const CAMPFIRE_TIMES: [&str; 2] = ["CookingTimes", "CookingTotalTimes"];
pub(super) const CAMPFIRE: &str = "minecraft:campfire";
const RECIPES_USED: &str = "RecipesUsed";

pub(super) fn read_campfire(c: &NbtCompound) -> [CookingSlot; CAMPFIRE_SLOTS] {
    let [cooked, total] = CAMPFIRE_TIMES.map(|key| match c.get(key) {
        Some(Nbt::IntArray(values)) => values.as_slice(),
        _ => &[],
    });
    let at =
        |values: &[i32], i: usize| u16::try_from(values.get(i).copied().unwrap_or(0)).unwrap_or(0);
    std::array::from_fn(|i| CookingSlot {
        cooked: at(cooked, i),
        total: at(total, i),
    })
}

pub(super) fn read_used(c: &NbtCompound) -> BTreeMap<String, u32> {
    let Some(used) = c.get(RECIPES_USED).and_then(Nbt::as_compound) else {
        return BTreeMap::new();
    };
    used.iter()
        .filter_map(|(name, n)| {
            let n = u32::try_from(int(Some(n))?).ok()?;
            Some((name.to_owned(), n))
        })
        .collect()
}

/// The keys that only furnaces and campfires have.
pub(super) fn write_cooking(c: &mut NbtCompound, block_entity: &str, data: &ContainerData) {
    if block_entity == CAMPFIRE {
        let slots = data.campfire;
        let values = [slots.map(|s| s.cooked), slots.map(|s| s.total)];
        for (key, value) in CAMPFIRE_TIMES.iter().zip(values) {
            c.insert(*key, Nbt::IntArray(value.map(i32::from).to_vec()));
        }
        return;
    }
    if !block_entity.ends_with("furnace") && block_entity != "minecraft:smoker" {
        return;
    }
    let t = data.furnace;
    for (key, value) in TIMERS
        .iter()
        .zip([t.lit, t.lit_total, t.cooked, t.cook_total])
    {
        c.insert(*key, Nbt::Short(i16::try_from(value).unwrap_or(i16::MAX)));
    }
    let mut used = NbtCompound::new();
    for (name, n) in &data.recipes_used {
        let n = i32::try_from(*n).unwrap_or(i32::MAX);
        used.insert(name.as_str(), Nbt::Int(n));
    }
    c.insert(RECIPES_USED, Nbt::Compound(used));
}
