//! The components of a stack as NBT, and stacks made from them.

use std::sync::Arc;

use crate::model::item::{ItemKind, ItemStack};
use crate::wire::{Encode, Nbt, NbtCompound, NbtList};

/// The changed components of a stack.
pub(in crate::storage::anvil) fn components(stack: &ItemStack) -> NbtCompound {
    let mut input = &*stack.components;
    if input.is_empty() {
        return NbtCompound::new();
    }
    NbtCompound::decode_stored(&mut input).unwrap_or_else(|e| {
        tracing::error!(
            minecraft.item.id = stack.kind.name,
            exception.message = %e,
            "bad item components"
        );
        NbtCompound::new()
    })
}

/// A stack with these components.
pub(in crate::storage::anvil) fn with(
    kind: &Arc<ItemKind>,
    count: u8,
    damage: u32,
    components: &NbtCompound,
) -> Option<ItemStack> {
    let mut stack = ItemStack::new(kind, count)?;
    stack.damage = damage;
    if components.iter().next().is_some() {
        let mut bytes = Vec::new();
        components.encode(&mut bytes);
        // A stack that keeps too much is not made.
        (bytes.len() <= crate::model::item::MAX_COMPONENT_BYTES).then_some(())?;
        stack.components = bytes.into();
    }
    Some(stack)
}

/// A list of one type; the callers never mix.
pub(in crate::storage::anvil) fn list(items: Vec<Nbt>) -> Nbt {
    Nbt::List(NbtList::new(items).unwrap_or_default())
}

pub(super) fn entries<'a>(c: &'a NbtCompound, key: &str) -> &'a [Nbt] {
    match c.get(key) {
        Some(Nbt::List(list)) => list.items(),
        _ => &[],
    }
}

pub(in crate::storage::anvil) fn number(value: Option<&Nbt>) -> Option<i32> {
    match value? {
        Nbt::Byte(v) => Some((*v).into()),
        Nbt::Short(v) => Some((*v).into()),
        Nbt::Int(v) => Some(*v),
        _ => None,
    }
}
