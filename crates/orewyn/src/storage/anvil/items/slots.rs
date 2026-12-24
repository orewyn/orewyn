//! Lists of stacks with their slots.

use super::{int, read_stack, write_stack};
use crate::model::item::{ItemStack, ItemTable};
use crate::protocol::{Nbt, NbtList};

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
