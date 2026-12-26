//! The equipment of armour stands in vanilla's NBT.

use orewyn_shared::world::Stand;

use crate::wire::{Nbt, NbtCompound, encode_to_vec};

/// The keys of `equipment`, in the order of [`Stand::equipment`].
pub(in crate::storage::anvil) const SLOTS: [&str; 6] =
    ["mainhand", "offhand", "feet", "legs", "chest", "head"];
/// Vanilla's bit of each slot of [`SLOTS`] in `DisabledSlots`.
const DISABLE: [u32; 6] = [0, 5, 1, 2, 3, 4];

/// Puts `stack` into `slot` of the equipment of the stand whose compound is `nbt`, which is
/// empty for a stand that the running world made. Returns the stack and the compound in
/// network NBT, or `None` where the stand keeps the slot shut to a hand.
pub(in crate::storage::anvil) fn dress_stand(
    nbt: &[u8],
    slot: usize,
    stack: Option<&NbtCompound>,
    by_hand: bool,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let worn = stack.map(encode_to_vec).unwrap_or_default();
    if nbt.is_empty() {
        return Some((worn, Vec::new()));
    }
    let mut entity = NbtCompound::decode_stored(&mut &*nbt).ok()?;
    let disabled = match entity.get("DisabledSlots") {
        Some(Nbt::Int(bits)) => bits.cast_unsigned(),
        _ => 0,
    };
    if by_hand && disabled & 1 << DISABLE.get(slot)? != 0 {
        return None;
    }
    let mut equipment = entity
        .get("equipment")
        .and_then(Nbt::as_compound)
        .cloned()
        .unwrap_or_default();
    let key = *SLOTS.get(slot)?;
    match stack {
        Some(stack) => {
            equipment.insert(key, Nbt::Compound(stack.clone()));
        }
        None => {
            equipment.remove(key);
        }
    }
    entity.insert("equipment", Nbt::Compound(equipment));
    Some((worn, encode_to_vec(&entity)))
}

/// Puts `stack` into the item frame whose compound is `nbt`, or empties it, as
/// [`dress_stand`] does a stand.
pub(in crate::storage::anvil) fn fill_frame(
    nbt: &[u8],
    stack: Option<&NbtCompound>,
    turn: u8,
) -> Option<(Vec<u8>, Vec<u8>)> {
    let item = stack.map(encode_to_vec).unwrap_or_default();
    if nbt.is_empty() {
        return Some((item, Vec::new()));
    }
    let mut entity = NbtCompound::decode_stored(&mut &*nbt).ok()?;
    match stack {
        Some(stack) => {
            entity.insert("Item", Nbt::Compound(stack.clone()));
        }
        None => {
            entity.remove("Item");
        }
    }
    entity.insert("ItemRotation", Nbt::Byte(turn.cast_signed()));
    Some((item, encode_to_vec(&entity)))
}

/// The `equipment` of a stand that the running world made. Bytes that do not read leave the
/// slot empty.
pub(super) fn worn(stand: &Stand) -> Option<NbtCompound> {
    let mut all = NbtCompound::new();
    for (slot, nbt) in SLOTS.iter().zip(&stand.equipment) {
        if let Ok(stack) = NbtCompound::decode_stored(&mut nbt.as_slice()) {
            all.insert(*slot, Nbt::Compound(stack));
        }
    }
    let wears = stand.equipment.iter().any(|s| !s.is_empty());
    wears.then_some(all)
}
