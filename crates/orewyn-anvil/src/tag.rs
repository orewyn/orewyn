//! The neutral [`Tag`] of generated data as NBT, and small NBT helpers that modules share.

use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};
use orewyn_shared::nbt::{element_type, is_wrapped};
use orewyn_shared::world::{Compound, Tag};

/// The compound as NBT.
pub(crate) fn compound(values: &Compound) -> NbtCompound {
    let mut out = NbtCompound::new();
    for (key, value) in values {
        out.insert(key.as_str(), nbt(value));
    }
    out
}

/// The value as NBT. A list whose items differ in type is wrapped, as vanilla writes it.
pub(crate) fn nbt(value: &Tag) -> Nbt {
    match value {
        Tag::Byte(v) => Nbt::Byte(*v),
        Tag::Short(v) => Nbt::Short(*v),
        Tag::Int(v) => Nbt::Int(*v),
        Tag::Long(v) => Nbt::Long(*v),
        Tag::Float(v) => Nbt::Float(*v),
        Tag::Double(v) => Nbt::Double(*v),
        Tag::ByteArray(v) => Nbt::ByteArray(v.clone()),
        Tag::String(v) => Nbt::String(v.clone()),
        Tag::List(v) => tag_list(v),
        Tag::Compound(v) => Nbt::Compound(compound(v)),
        Tag::IntArray(v) => Nbt::IntArray(v.clone()),
        Tag::LongArray(v) => Nbt::LongArray(v.clone()),
    }
}

/// A list in the form that vanilla writes it.
fn tag_list(items: &[Tag]) -> Nbt {
    let element = element_type(items);
    let wrapped = |item: &Tag| {
        if is_wrapped(element, item) {
            Nbt::Compound(NbtCompound::new().with("", nbt(item)))
        } else {
            nbt(item)
        }
    };
    list(items.iter().map(wrapped).collect())
}

/// A list of one type; no caller mixes them.
pub(crate) fn list(items: Vec<Nbt>) -> Nbt {
    Nbt::List(NbtList::new(items).unwrap_or_default())
}

/// The network NBT of `compound`; no bytes for no entry.
pub(crate) fn bytes_or_none(compound: &NbtCompound) -> Vec<u8> {
    if compound.is_empty() {
        Vec::new()
    } else {
        encode_to_vec(compound)
    }
}

/// A UUID as the int array that vanilla saves.
pub(crate) fn uuid_ints(uuid: [u8; 16]) -> [i32; 4] {
    let mut out = [0; 4];
    for (out, part) in out.iter_mut().zip(uuid.as_chunks::<4>().0) {
        *out = i32::from_be_bytes(*part);
    }
    out
}
