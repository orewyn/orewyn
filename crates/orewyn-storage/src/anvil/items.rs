//! Item stacks in vanilla's NBT: `id`, `count` and `components`, in the `Items` of a container
//! block entity and in a player file
//! ([ADR 0247](../../../docs/adr/0247-items-in-the-vanilla-format.md)).
//!
//! An item that the data does not have is left out, with a warning.

use std::collections::BTreeMap;

use orewyn_model::item::{
    CAMPFIRE_SLOTS, ContainerData, ContainerFormat, CookingSlot, FurnaceTimes, ItemStack, ItemTable,
};
use orewyn_protocol::{Encode, Nbt, NbtCompound, NbtList};

const DAMAGE: &str = "minecraft:damage";

fn int(nbt: Option<&Nbt>) -> Option<i64> {
    match nbt? {
        Nbt::Byte(v) => Some((*v).into()),
        Nbt::Short(v) => Some((*v).into()),
        Nbt::Int(v) => Some((*v).into()),
        Nbt::Long(v) => Some(*v),
        _ => None,
    }
}

/// One stack of its compound.
pub(crate) fn read_stack(table: &ItemTable, c: &NbtCompound) -> Option<ItemStack> {
    let name = c.get("id")?.as_str()?;
    let Some(kind) = table.get(name) else {
        tracing::warn!(item = name, "an unknown item is left out");
        return None;
    };
    // Vanilla leaves a count of 1 out.
    let count = u8::try_from(int(c.get("count")).unwrap_or(1)).ok()?;
    let mut stack = ItemStack::new(kind, count)?;
    if let Some(components) = c.get("components").and_then(Nbt::as_compound) {
        let mut kept = NbtCompound::new();
        for (key, value) in components.iter() {
            if key == DAMAGE {
                stack.damage = u32::try_from(int(Some(value)).unwrap_or(0)).unwrap_or(0);
            } else {
                kept.insert(key, value.clone());
            }
        }
        if kept.iter().next().is_some() {
            let mut bytes = Vec::new();
            kept.encode(&mut bytes);
            stack.components = bytes.into();
        }
    }
    Some(stack)
}

/// The compound of one stack.
pub(crate) fn write_stack(stack: &ItemStack) -> NbtCompound {
    let mut c = NbtCompound::new()
        .with("id", Nbt::String(stack.kind.name.clone()))
        .with("count", Nbt::Int(stack.count.into()));
    let mut input = &*stack.components;
    let mut components = if input.is_empty() {
        NbtCompound::new()
    } else {
        NbtCompound::decode_stored(&mut input).unwrap_or_else(|e| {
            tracing::error!(item = stack.kind.name, "bad item components: {e}");
            NbtCompound::new()
        })
    };
    if stack.damage > 0 {
        let damage = i32::try_from(stack.damage).unwrap_or(i32::MAX);
        components.insert(DAMAGE, Nbt::Int(damage));
    }
    if components.iter().next().is_some() {
        c.insert("components", Nbt::Compound(components));
    }
    c
}

/// The stacks of a list whose entries have a `Slot`.
pub(crate) fn read_slots(table: &ItemTable, list: Option<&Nbt>) -> Vec<(u8, ItemStack)> {
    let Some(Nbt::List(list)) = list else {
        return Vec::new();
    };
    list.items()
        .iter()
        .filter_map(Nbt::as_compound)
        .filter_map(|c| {
            let slot = u8::try_from(int(c.get("Slot"))?).ok()?;
            Some((slot, read_stack(table, c)?))
        })
        .collect()
}

/// The list of stacks with their slots.
pub(crate) fn write_slots<'a>(items: impl Iterator<Item = (u8, &'a ItemStack)>) -> Nbt {
    let entries = items
        .map(|(slot, stack)| {
            let c = write_stack(stack).with("Slot", Nbt::Byte(slot.cast_signed()));
            Nbt::Compound(c)
        })
        .collect();
    // All entries are compounds, so the list is never mixed.
    Nbt::List(NbtList::new(entries).unwrap_or_default())
}

/// The keys of a campfire: how long each place has cooked, and how long it has to.
const CAMPFIRE_TIMES: [&str; 2] = ["CookingTimes", "CookingTotalTimes"];
const CAMPFIRE: &str = "minecraft:campfire";
const RECIPES_USED: &str = "RecipesUsed";

fn read_campfire(c: &NbtCompound) -> [CookingSlot; CAMPFIRE_SLOTS] {
    let [cooked, total] = CAMPFIRE_TIMES.map(|key| match c.get(key) {
        Some(Nbt::IntArray(values)) => values.as_slice(),
        _ => &[],
    });
    let at = |values: &[i32], i: usize| {
        u16::try_from(values.get(i).copied().unwrap_or(0)).unwrap_or(0)
    };
    std::array::from_fn(|i| CookingSlot {
        cooked: at(cooked, i),
        total: at(total, i),
    })
}

fn read_used(c: &NbtCompound) -> BTreeMap<String, u32> {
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
fn write_cooking(c: &mut NbtCompound, block_entity: &str, data: &ContainerData) {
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

/// The vanilla format of container block entities.
#[derive(Debug, Clone, Copy, Default)]
pub struct VanillaContainers;

const TIMERS: [&str; 4] = [
    "lit_time_remaining",
    "lit_total_time",
    "cooking_time_spent",
    "cooking_total_time",
];

fn decode(nbt: &[u8]) -> NbtCompound {
    let mut input = nbt;
    if input.is_empty() {
        return NbtCompound::new();
    }
    NbtCompound::decode_stored(&mut input).unwrap_or_else(|e| {
        tracing::error!("bad block entity: {e}");
        NbtCompound::new()
    })
}

impl ContainerFormat for VanillaContainers {
    fn check(&self, nbt: &[u8]) -> Result<Vec<u8>, String> {
        let mut input = nbt;
        let mut c = NbtCompound::decode_stored(&mut input)
            .map_err(|e| format!("a block entity's NBT: {e}"))?;
        if !input.is_empty() {
            return Err("bytes follow a block entity's NBT".to_owned());
        }
        if !matches!(c.get("id"), Some(Nbt::String(_))) {
            return Err("a block entity names no type in `id`".to_owned());
        }
        for key in ["x", "y", "z"] {
            c.remove(key);
        }
        let mut out = Vec::new();
        c.encode(&mut out);
        Ok(out)
    }

    fn read(&self, table: &ItemTable, nbt: &[u8]) -> ContainerData {
        let c = decode(nbt);
        let [lit, lit_total, cooked, cook_total] =
            TIMERS.map(|k| u16::try_from(int(c.get(k)).unwrap_or(0)).unwrap_or(0));
        ContainerData {
            items: read_slots(table, c.get("Items")),
            furnace: FurnaceTimes {
                lit,
                lit_total,
                cooked,
                cook_total,
            },
            recipes_used: read_used(&c),
            campfire: read_campfire(&c),
        }
    }

    fn write(&self, old: &[u8], block_entity: &str, data: &ContainerData) -> Vec<u8> {
        let mut c = decode(old);
        c.insert("id", Nbt::String(block_entity.to_owned()));
        let items = data.items.iter().map(|(slot, stack)| (*slot, stack));
        c.insert("Items", write_slots(items));
        write_cooking(&mut c, block_entity, data);
        let mut out = Vec::new();
        c.encode(&mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orewyn_model::item::ItemKind;

    #[test]
    fn a_block_entity_round_trips_and_keeps_unknown_keys() {
        let table = ItemTable::new([ItemKind::plain("minecraft:stick", 1, 64)]);
        let mut stick = ItemStack::new(table.get("stick").unwrap(), 7).unwrap();
        stick.damage = 3;
        let mut kept = NbtCompound::new();
        kept.insert("minecraft:custom_name", Nbt::String("Wand".into()));
        let mut bytes = Vec::new();
        kept.encode(&mut bytes);
        stick.components = bytes.into();
        let mut old = Vec::new();
        NbtCompound::new()
            .with("Lock", Nbt::String("key".into()))
            .encode(&mut old);
        let data = ContainerData {
            items: vec![(4, stick)],
            furnace: FurnaceTimes::default(),
            ..ContainerData::default()
        };
        let format = VanillaContainers;
        let nbt = format.write(&old, "minecraft:chest", &data);
        assert_eq!(format.read(&table, &nbt), data);
        assert_eq!(decode(&nbt).get("Lock"), Some(&Nbt::String("key".into())));
    }
}
