//! The neutral [`Tag`] of generated data as NBT.

use crate::protocol::{Nbt, NbtCompound, NbtList};
use orewyn_shared::world::{Compound, Tag};

/// The compound as NBT.
pub(crate) fn compound(values: &Compound) -> NbtCompound {
    let mut out = NbtCompound::new();
    for (key, value) in values {
        out.insert(key.as_str(), nbt(value));
    }
    out
}

/// The value as NBT. A list whose items differ in type becomes empty: no writer makes one.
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
        Tag::List(v) => Nbt::List(NbtList::new(v.iter().map(nbt).collect()).unwrap_or_default()),
        Tag::Compound(v) => Nbt::Compound(compound(v)),
        Tag::IntArray(v) => Nbt::IntArray(v.clone()),
        Tag::LongArray(v) => Nbt::LongArray(v.clone()),
    }
}
