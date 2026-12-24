//! The NBT of the block entities that a generator wrote.

use crate::protocol::{Nbt, NbtCompound, NbtList, encode_to_vec};
use orewyn_shared::world::{Compound, Tag};

/// The data of a block entity as the chunk model holds it: network NBT.
#[must_use]
pub fn block_entity_nbt(data: &Compound) -> Vec<u8> {
    encode_to_vec(&compound(data))
}

fn compound(data: &Compound) -> NbtCompound {
    let mut out = NbtCompound::new();
    for (name, value) in data {
        out.insert(name.as_str(), tag(value));
    }
    out
}

fn tag(value: &Tag) -> Nbt {
    match value {
        Tag::Byte(v) => Nbt::Byte(*v),
        Tag::Short(v) => Nbt::Short(*v),
        Tag::Int(v) => Nbt::Int(*v),
        Tag::Long(v) => Nbt::Long(*v),
        Tag::Float(v) => Nbt::Float(*v),
        Tag::Double(v) => Nbt::Double(*v),
        Tag::ByteArray(v) => Nbt::ByteArray(v.clone()),
        Tag::String(v) => Nbt::String(v.clone()),
        // ponytail: a list of mixed types, which no generated data has, becomes empty. Upgrade
        // path: wrap each value as vanilla does.
        Tag::List(v) => Nbt::List(NbtList::new(v.iter().map(tag).collect()).unwrap_or_default()),
        Tag::Compound(v) => Nbt::Compound(compound(v)),
        Tag::IntArray(v) => Nbt::IntArray(v.clone()),
        Tag::LongArray(v) => Nbt::LongArray(v.clone()),
    }
}
