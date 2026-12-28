//! The binary form of a [`Compound`]: network NBT, a compound tag with no name. A plugin and the
//! instance exchange item components in it. Strings are Java's modified UTF-8.

mod read;

use super::{Compound, Tag};
use crate::world::prelude::Vec;
pub use orewyn_nbt::write_string;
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

orewyn_nbt::writer! {
    Tag { ByteArray, IntArray, LongArray }
    fn kind;
    fn write_payload;
    fn write_compound(compound: &Compound) = compound;
    string = write_string;
    list(items) = (items.first().map_or(0, kind), items);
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
