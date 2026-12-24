//! The binary form of a [`Compound`]: network NBT, a compound tag with no name. A plugin and the
//! instance exchange item components in it. Strings are Java's modified UTF-8.

mod read;

use super::{Compound, Tag};
use crate::world::prelude::Vec;
pub use read::read;

/// The bytes are not one network NBT compound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the bytes are not a network NBT compound")]
pub struct NotACompound;

/// The network NBT of a compound.
#[must_use]
pub fn write(compound: &Compound) -> Vec<u8> {
    let mut out = vec![10];
    write_compound(compound, &mut out);
    out
}

const fn kind(tag: &Tag) -> u8 {
    match tag {
        Tag::Byte(_) => 1,
        Tag::Short(_) => 2,
        Tag::Int(_) => 3,
        Tag::Long(_) => 4,
        Tag::Float(_) => 5,
        Tag::Double(_) => 6,
        Tag::ByteArray(_) => 7,
        Tag::String(_) => 8,
        Tag::List(_) => 9,
        Tag::Compound(_) => 10,
        Tag::IntArray(_) => 11,
        Tag::LongArray(_) => 12,
    }
}

fn length(n: usize, out: &mut Vec<u8>) {
    out.extend(i32::try_from(n).unwrap_or(i32::MAX).to_be_bytes());
}

/// Appends a string as NBT holds it: a u16 length and Java's modified UTF-8. A string
/// of more than 65535 encoded bytes is cut after the last character that fits whole, as
/// a client cannot decode a part of one.
// ponytail: vanilla throws instead of cutting. Upgrade to a bounded NBT string type if
// a caller ever needs to know.
pub fn write_string(s: &str, out: &mut Vec<u8>) {
    let start = out.len();
    out.extend([0, 0]);
    let mut len = 0u16;
    for c in s.chars() {
        let whole = out.len();
        for &unit in c.encode_utf16(&mut [0; 2]).iter() {
            write_unit(unit, out);
        }
        match u16::try_from(out.len() - start - 2) {
            Ok(fits) => len = fits,
            Err(_) => {
                out.truncate(whole);
                break;
            }
        }
    }
    out[start..start + 2].copy_from_slice(&len.to_be_bytes());
}

/// One UTF-16 code unit in modified UTF-8.
fn write_unit(unit: u16, out: &mut Vec<u8>) {
    let [high, low] = unit.to_be_bytes();
    let six = |v: u16| 0x80 | (v.to_be_bytes()[1] & 0x3f);
    match unit {
        0x0001..=0x007f => out.push(low),
        0x0000 | 0x0080..=0x07ff => out.extend([0xc0 | (high << 2) | (low >> 6), six(unit)]),
        _ => out.extend([0xe0 | (high >> 4), six(unit >> 6), six(unit)]),
    }
}

fn write_compound(compound: &Compound, out: &mut Vec<u8>) {
    for (name, value) in compound {
        out.push(kind(value));
        write_string(name, out);
        write_payload(value, out);
    }
    out.push(0);
}

fn write_payload(tag: &Tag, out: &mut Vec<u8>) {
    match tag {
        Tag::Byte(v) => out.extend(v.to_be_bytes()),
        Tag::Short(v) => out.extend(v.to_be_bytes()),
        Tag::Int(v) => out.extend(v.to_be_bytes()),
        Tag::Long(v) => out.extend(v.to_be_bytes()),
        Tag::Float(v) => out.extend(v.to_be_bytes()),
        Tag::Double(v) => out.extend(v.to_be_bytes()),
        Tag::ByteArray(v) => {
            length(v.len(), out);
            out.extend(v.iter().flat_map(|b| b.to_be_bytes()));
        }
        Tag::String(v) => write_string(v, out),
        Tag::List(items) => {
            out.push(items.first().map_or(0, kind));
            length(items.len(), out);
            for item in items {
                write_payload(item, out);
            }
        }
        Tag::Compound(v) => write_compound(v, out),
        Tag::IntArray(v) => {
            length(v.len(), out);
            out.extend(v.iter().flat_map(|i| i.to_be_bytes()));
        }
        Tag::LongArray(v) => {
            length(v.len(), out);
            out.extend(v.iter().flat_map(|i| i.to_be_bytes()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::prelude::ToOwned;
    use proptest::prelude::*;

    #[test]
    fn a_compound_of_every_type_reads_back() {
        let compound = Compound::from([
            ("b".to_owned(), Tag::Byte(-1)),
            ("s".to_owned(), Tag::String("a\0é€😀".to_owned())),
            ("l".to_owned(), Tag::List(vec![Tag::Float(1.5)])),
            ("empty".to_owned(), Tag::List(Vec::new())),
            ("c".to_owned(), Tag::Compound(Compound::new())),
            ("ba".to_owned(), Tag::ByteArray(vec![1, -2])),
            ("ia".to_owned(), Tag::IntArray(vec![3])),
            ("la".to_owned(), Tag::LongArray(vec![4])),
            ("sh".to_owned(), Tag::Short(5)),
            ("i".to_owned(), Tag::Int(6)),
            ("lo".to_owned(), Tag::Long(7)),
            ("d".to_owned(), Tag::Double(8.0)),
        ]);
        assert_eq!(read(&write(&compound)), Ok(compound));
    }

    /// A cut inside a character makes a client disconnect (#657).
    #[test]
    fn a_string_too_long_to_send_is_cut_between_characters() {
        let long = "😀".repeat(20_000);
        let compound = Compound::from([("s".to_owned(), Tag::String(long))]);
        let kept = Tag::String("😀".repeat(usize::from(u16::MAX) / 6));
        let read = read(&write(&compound)).map(|c| c.get("s") == Some(&kept));
        assert_eq!(read, Ok(true));
    }

    proptest! {
        #[test]
        fn any_bytes_read_without_a_panic(bytes in proptest::collection::vec(any::<u8>(), 0..200)) {
            let _ = read(&bytes);
        }
    }
}
