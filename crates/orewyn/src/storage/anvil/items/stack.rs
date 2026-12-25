//! One stack and its compound.

use crate::model::item::{ItemStack, ItemTable};
use crate::wire::{Encode, Nbt, NbtCompound};

mod gear;
mod trades;

const DAMAGE: &str = "minecraft:damage";

pub(super) fn int(nbt: Option<&Nbt>) -> Option<i64> {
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
        tracing::warn!(minecraft.item.id = name, "an unknown item is left out");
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
