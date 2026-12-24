//! Item stacks as compounds, listed by slot.

use super::{DAMAGE, int, read_stack};
use crate::model::item::{ItemStack, ItemTable};
use crate::wire::{Nbt, NbtCompound, NbtList};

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
