//! Writing NBT payloads.

use super::{Nbt, NbtCompound, tag};
use crate::wire::codec::Encode;
use orewyn_shared::world::tag::binary::write_string;

impl Nbt {
    pub(super) fn write_payload(&self, out: &mut Vec<u8>) {
        match self {
            Self::Byte(v) => v.encode(out),
            Self::Short(v) => v.encode(out),
            Self::Int(v) => v.encode(out),
            Self::Long(v) => v.encode(out),
            Self::Float(v) => v.encode(out),
            Self::Double(v) => v.encode(out),
            Self::ByteArray(v) => {
                write_array_len(out, v.len());
                out.extend(v.iter().map(|b| b.cast_unsigned()));
            }
            Self::String(s) => write_string(s, out),
            Self::List(list) => {
                out.push(list.element);
                write_array_len(out, list.items.len());
                for item in &list.items {
                    item.write_payload(out);
                }
            }
            Self::Compound(c) => c.write_payload(out),
            Self::IntArray(v) => {
                write_array_len(out, v.len());
                for i in v {
                    i.encode(out);
                }
            }
            Self::LongArray(v) => {
                write_array_len(out, v.len());
                for i in v {
                    i.encode(out);
                }
            }
        }
    }
}

impl NbtCompound {
    pub(super) fn write_payload(&self, out: &mut Vec<u8>) {
        for (name, value) in &self.0 {
            out.push(value.id());
            write_string(name, out);
            value.write_payload(out);
        }
        out.push(tag::END);
    }
}

fn write_array_len(out: &mut Vec<u8>, len: usize) {
    // In-memory arrays are far shorter than i32::MAX: they come from frames.
    i32::try_from(len).unwrap_or(i32::MAX).encode(out);
}
