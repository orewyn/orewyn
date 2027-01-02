//! [`Tag`] is the NBT value of plugins and contracts. This module has its binary form
//! (big-endian, Java edition) and the gzip wrapper ([`gzip`]) that files of it usually have.
//! It reads what vanilla reads and writes what vanilla reads
//! ([ADR-0798](../../../docs/adr/ADR-0798-plugins-have-one-nbt-value-type.md)). The readers of
//! `orewyn_shared::schematic` and `orewyn_shared::structure_file` are built on it, and so can a
//! reader of another format be. Plugins have this module as `orewyn_shared::nbt`.
//!
//! ```
//! use orewyn_nbt::file::{self as nbt, Compound, Tag, gzip};
//!
//! let root = Compound::from([("DataVersion".into(), Tag::Int(4790))]);
//! let file = gzip::deflate(&nbt::write(&root));
//! assert_eq!(nbt::read(&gzip::inflate(&file, 1 << 20)?)?, root);
//! # Ok::<(), nbt::Error>(())
//! ```

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

mod clone;
mod find;
pub mod gzip;
mod read;
mod write;

pub use find::find_long;
pub use read::{read, read_unnamed, unwrapped};
pub use write::{element_type, is_wrapped, write, write_unnamed};

#[cfg(test)]
mod tests;

/// Why NBT, or its gzip wrapper, could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The gzip wrapper or the deflate data is bad.
    Gzip(&'static str),
    /// The NBT is bad.
    Nbt(&'static str),
}

impl Error {
    /// What is wrong, without the words that [`Display`](core::fmt::Display) puts before it.
    #[must_use]
    pub const fn why(&self) -> &'static str {
        match self {
            Self::Gzip(why) | Self::Nbt(why) => why,
        }
    }
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "the NBT is not valid: {}", self.why())
    }
}

impl core::error::Error for Error {}

/// Named values. They are in the order of their names, so equal compounds give equal bytes.
pub type Compound = BTreeMap<String, Tag>;

/// One value. The variants are the tag types of NBT.
#[derive(Debug, PartialEq)]
pub enum Tag {
    /// A signed byte, also how a boolean is saved.
    Byte(i8),
    /// A signed 16-bit integer.
    Short(i16),
    /// A signed 32-bit integer.
    Int(i32),
    /// A signed 64-bit integer.
    Long(i64),
    /// A 32-bit float.
    Float(f32),
    /// A 64-bit float.
    Double(f64),
    /// An array of signed bytes. [`Tag::from_unsigned`] and [`Tag::unsigned`] take it as
    /// unsigned ones.
    ByteArray(Vec<i8>),
    /// A string.
    String(String),
    /// A list of values. Their types can differ, as in vanilla.
    List(Vec<Tag>),
    /// Named values.
    Compound(Compound),
    /// An array of 32-bit integers.
    IntArray(Vec<i32>),
    /// An array of 64-bit integers.
    LongArray(Vec<i64>),
}

impl Tag {
    /// The entry `name` of a compound.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Tag> {
        match self {
            Self::Compound(entries) => entries.get(name),
            _ => None,
        }
    }

    /// A whole number of any width.
    #[must_use]
    pub fn int(&self) -> Option<i64> {
        match self {
            Self::Byte(v) => Some(i64::from(*v)),
            Self::Short(v) => Some(i64::from(*v)),
            Self::Int(v) => Some(i64::from(*v)),
            Self::Long(v) => Some(*v),
            _ => None,
        }
    }

    /// A byte array of unsigned bytes, such as the block data of a schematic.
    #[must_use]
    pub fn from_unsigned(bytes: &[u8]) -> Self {
        Self::ByteArray(bytes.iter().map(|b| b.cast_signed()).collect())
    }

    /// The bytes of a byte array, as unsigned ones.
    #[must_use]
    pub fn unsigned(&self) -> Option<Vec<u8>> {
        match self {
            Self::ByteArray(bytes) => Some(bytes.iter().map(|b| b.cast_unsigned()).collect()),
            _ => None,
        }
    }
}
