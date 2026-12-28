//! Writing NBT.

use alloc::string::String;
use alloc::vec::Vec;

use super::Tag;

crate::writer! {
    Tag { Bytes, Ints, Longs }
    fn kind;
    /// Writes a tag without its type and name. The network form of a compound is the byte 10
    /// and then this.
    pub fn write_payload;
    fn compound(entries: &Vec<(String, Tag)>) = entries;
    string = string;
    list(items) = (items.first().map_or(0, kind), items);
}

/// Writes `root` as the root of a file: a compound with an empty name. `root` is a
/// [`Tag::Compound`]. Names and strings are cut at 65535 bytes, the most that NBT holds.
pub fn write(root: &Tag, out: &mut Vec<u8>) {
    out.extend([kind(root), 0, 0]);
    write_payload(root, out);
}

/// A name or string. NBT cannot hold more than 65535 bytes, so the rest is cut.
fn string(s: &str, out: &mut Vec<u8>) {
    let n = u16::try_from(s.len()).unwrap_or(u16::MAX);
    out.extend(n.to_be_bytes());
    out.extend(&s.as_bytes()[..usize::from(n)]);
}
