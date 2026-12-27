//! Writing NBT.

use alloc::vec::Vec;

use super::Tag;

/// Writes `root` as the root of a file: a compound with an empty name. `root` is a
/// [`Tag::Compound`]. Names and strings are cut at 65535 bytes, the most that NBT holds.
pub fn write(root: &Tag, out: &mut Vec<u8>) {
    out.extend([kind(root), 0, 0]);
    write_payload(root, out);
}

fn kind(tag: &Tag) -> u8 {
    match tag {
        Tag::Byte(_) => 1,
        Tag::Short(_) => 2,
        Tag::Int(_) => 3,
        Tag::Long(_) => 4,
        Tag::Float(_) => 5,
        Tag::Double(_) => 6,
        Tag::Bytes(_) => 7,
        Tag::String(_) => 8,
        Tag::List(_) => 9,
        Tag::Compound(_) => 10,
        Tag::Ints(_) => 11,
        Tag::Longs(_) => 12,
    }
}

/// A length. What is written was built in memory, far below `i32::MAX` items.
fn length(n: usize, out: &mut Vec<u8>) {
    out.extend(i32::try_from(n).unwrap_or(i32::MAX).to_be_bytes());
}

/// A name or string. NBT cannot hold more than 65535 bytes, so the rest is cut.
fn string(s: &str, out: &mut Vec<u8>) {
    let n = u16::try_from(s.len()).unwrap_or(u16::MAX);
    out.extend(n.to_be_bytes());
    out.extend(&s.as_bytes()[..usize::from(n)]);
}

/// Writes a tag without its type and name. The network form of a compound is the byte 10
/// and then this.
pub fn write_payload(tag: &Tag, out: &mut Vec<u8>) {
    match tag {
        Tag::Byte(v) => out.extend(v.to_be_bytes()),
        Tag::Short(v) => out.extend(v.to_be_bytes()),
        Tag::Int(v) => out.extend(v.to_be_bytes()),
        Tag::Long(v) => out.extend(v.to_be_bytes()),
        Tag::Float(v) => out.extend(v.to_be_bytes()),
        Tag::Double(v) => out.extend(v.to_be_bytes()),
        Tag::Bytes(v) => {
            length(v.len(), out);
            out.extend(v);
        }
        Tag::String(v) => string(v, out),
        Tag::List(items) => {
            out.push(items.first().map_or(0, kind));
            length(items.len(), out);
            for i in items {
                write_payload(i, out);
            }
        }
        Tag::Compound(entries) => {
            for (name, value) in entries {
                out.push(kind(value));
                string(name, out);
                write_payload(value, out);
            }
            out.push(0);
        }
        Tag::Ints(v) => {
            length(v.len(), out);
            for i in v {
                out.extend(i.to_be_bytes());
            }
        }
        Tag::Longs(v) => {
            length(v.len(), out);
            for i in v {
                out.extend(i.to_be_bytes());
            }
        }
    }
}
