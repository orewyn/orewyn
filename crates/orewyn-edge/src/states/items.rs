//! Neutral item stacks as packets have them, and back from a creative client. The
//! components go through [`ComponentCodec`].

use crate::model::CreativeItem;
use crate::model::item::ItemStack;
use crate::protocol::generated::types::ItemStack as Wire;
use crate::protocol::generated::types::{ComponentPatch, DataComponent, UntrustedItemStack};
use crate::protocol::{Encode, NbtCompound, Patch, VarInt};

use crate::edge::components::ComponentCodec;

/// The patch of the stored components; empty for components that cannot be read.
fn changes(codec: &ComponentCodec, components: &[u8]) -> ComponentPatch {
    let mut input = components;
    let stored = if input.is_empty() {
        NbtCompound::new()
    } else {
        NbtCompound::decode_stored(&mut input).unwrap_or_default()
    };
    codec.patch(&stored)
}

pub(crate) fn wire(codec: &ComponentCodec, stack: Option<&ItemStack>) -> Wire {
    let Some(stack) = stack else {
        return Wire::Empty;
    };
    let mut components = changes(codec, &stack.components);
    if stack.damage > 0 {
        components.changes.added.push(DataComponent::Damage {
            value: VarInt(i32::try_from(stack.damage).unwrap_or(i32::MAX)),
        });
    }
    Wire::Stack {
        count: VarInt(stack.count.into()),
        item: VarInt(stack.kind.id),
        components,
    }
}

/// What a creative client put in a slot; `None` empties it.
pub(crate) fn creative(codec: &ComponentCodec, stack: &UntrustedItemStack) -> Option<CreativeItem> {
    let UntrustedItemStack::Stack {
        count,
        item,
        components,
    } = stack
    else {
        return None;
    };
    let Patch { added, removed } = &components.changes;
    let mut damage = 0;
    let mut kept = Vec::with_capacity(added.len());
    for component in added {
        match &component.0 {
            DataComponent::Damage { value } => damage = u32::try_from(value.0).unwrap_or(0),
            other => kept.push(other),
        }
    }
    let mut stored = codec.stored(kept, removed);
    // Stacks merge when their components are the same bytes, and a vanilla client keeps the
    // entries of a compound in no order. The order of names is the one plugins write.
    stored.sort();
    let mut bytes = Vec::new();
    if stored.iter().next().is_some() {
        stored.encode(&mut bytes);
    }
    Some(CreativeItem {
        item: item.0,
        count: count.0,
        damage,
        components: bytes,
    })
}
