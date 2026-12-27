//! Which component data a stack can keep.

use crate::wire::{Nbt, NbtCompound};

use super::{MAX_COMPONENT_BYTES, MAX_COMPONENT_DEPTH};

/// Whether `levels` compounds and lists, or fewer, hold everything in `nbt`.
fn within(nbt: &Nbt, levels: usize) -> bool {
    let inside = |value| levels > 0 && within(value, levels - 1);
    match nbt {
        Nbt::Compound(compound) => levels > 0 && compound.iter().all(|(_, v)| inside(v)),
        Nbt::List(list) => levels > 0 && list.items().iter().all(inside),
        _ => true,
    }
}

/// Whether a stack can keep these components: an encoded compound, or nothing.
#[must_use]
pub fn keeps_components(mut bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return true;
    }
    bytes.len() <= MAX_COMPONENT_BYTES
        && NbtCompound::decode_stored(&mut bytes)
            .is_ok_and(|c| within(&Nbt::Compound(c), MAX_COMPONENT_DEPTH))
}
