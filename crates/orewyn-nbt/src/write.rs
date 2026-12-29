//! Writing NBT payloads: a list keeps the type of its items, also when it is empty.

use alloc::vec::Vec;

use super::{Nbt, NbtCompound, tag, write_length, write_string};

/// The tag type ID.
pub(super) fn id(value: &Nbt) -> u8 {
    match value {
        Nbt::Byte(_) => tag::BYTE,
        Nbt::Short(_) => tag::SHORT,
        Nbt::Int(_) => tag::INT,
        Nbt::Long(_) => tag::LONG,
        Nbt::Float(_) => tag::FLOAT,
        Nbt::Double(_) => tag::DOUBLE,
        Nbt::ByteArray(_) => tag::BYTE_ARRAY,
        Nbt::String(_) => tag::STRING,
        Nbt::List(_) => tag::LIST,
        Nbt::Compound(_) => tag::COMPOUND,
        Nbt::IntArray(_) => tag::INT_ARRAY,
        Nbt::LongArray(_) => tag::LONG_ARRAY,
    }
}

/// A value without its type and name.
fn payload(value: &Nbt, out: &mut Vec<u8>) {
    match value {
        Nbt::Byte(v) => out.extend(v.to_be_bytes()),
        Nbt::Short(v) => out.extend(v.to_be_bytes()),
        Nbt::Int(v) => out.extend(v.to_be_bytes()),
        Nbt::Long(v) => out.extend(v.to_be_bytes()),
        Nbt::Float(v) => out.extend(v.to_be_bytes()),
        Nbt::Double(v) => out.extend(v.to_be_bytes()),
        Nbt::ByteArray(v) => {
            write_length(v.len(), out);
            out.extend(v.iter().map(|b| b.cast_unsigned()));
        }
        Nbt::String(s) => write_string(s, out),
        Nbt::List(list) => {
            out.push(list.element);
            write_length(list.items.len(), out);
            for item in &list.items {
                payload(item, out);
            }
        }
        Nbt::Compound(c) => entries(c, out),
        Nbt::IntArray(v) => {
            write_length(v.len(), out);
            for i in v {
                out.extend(i.to_be_bytes());
            }
        }
        Nbt::LongArray(v) => {
            write_length(v.len(), out);
            for i in v {
                out.extend(i.to_be_bytes());
            }
        }
    }
}

/// The entries of a compound and its end tag.
fn entries(compound: &NbtCompound, out: &mut Vec<u8>) {
    for (name, value) in compound.iter() {
        out.push(id(value));
        write_string(name, out);
        payload(value, out);
    }
    out.push(tag::END);
}

impl Nbt {
    /// Writes the tag without its type and name.
    pub fn write_payload(&self, out: &mut Vec<u8>) {
        payload(self, out);
    }
}

impl NbtCompound {
    /// Writes the entries and the end tag, without the type and name of the compound.
    pub fn write_payload(&self, out: &mut Vec<u8>) {
        entries(self, out);
    }
}
