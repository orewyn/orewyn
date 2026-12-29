//! NBT, the binary named tags of Java Edition, in one crate. The root holds [`Nbt`], the value
//! of the network and of the world formats, with NBT paths and the text form. [`file`] holds
//! [`file::Tag`], the value that plugins and contracts use, with the gzip wrapper of its files. The crate also holds the decode
//! error of the wire and the byte primitives that NBT shares with the other codecs.
//!
//! It is `no_std`, so a plugin that uses it has no WASI imports.
#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::indexing_slicing)]

#[cfg_attr(test, macro_use)]
extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

mod bytes;
mod compound;
pub mod error;
#[allow(clippy::indexing_slicing, reason = "each index is checked before")]
pub mod file;
mod mutf8;
mod named;
mod owned;
pub mod path;
mod read;
pub mod snbt;
mod write;

pub use bytes::{reserve_for, take, take_array, write_length};
pub use mutf8::{decode_string, write_string};
pub use read::read_network;

/// The deepest nesting of lists and compounds, as in vanilla.
pub const MAX_DEPTH: usize = 512;

/// The tag type IDs.
#[allow(missing_docs, reason = "each name is its tag type")]
pub mod tag {
    pub const END: u8 = 0;
    pub const BYTE: u8 = 1;
    pub const SHORT: u8 = 2;
    pub const INT: u8 = 3;
    pub const LONG: u8 = 4;
    pub const FLOAT: u8 = 5;
    pub const DOUBLE: u8 = 6;
    pub const BYTE_ARRAY: u8 = 7;
    pub const STRING: u8 = 8;
    pub const LIST: u8 = 9;
    pub const COMPOUND: u8 = 10;
    pub const INT_ARRAY: u8 = 11;
    pub const LONG_ARRAY: u8 = 12;
}

/// One NBT tag.
#[derive(Debug, Clone)]
pub enum Nbt {
    /// A signed byte.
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
    /// An array of signed bytes.
    ByteArray(Vec<i8>),
    /// A string.
    String(String),
    /// A list of tags of one type.
    List(NbtList),
    /// Named tags.
    Compound(NbtCompound),
    /// An array of 32-bit integers.
    IntArray(Vec<i32>),
    /// An array of 64-bit integers.
    LongArray(Vec<i64>),
}

/// A list of tags that all have the same type.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NbtList {
    element: u8,
    items: Vec<Nbt>,
}

/// Named tags in their wire order. Names are unique.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NbtCompound(Vec<(String, Nbt)>);

/// A list held tags of different types.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("an NBT list must hold tags of one type")]
pub struct MixedListError;

impl Nbt {
    /// The tag type ID.
    #[must_use]
    pub fn id(&self) -> u8 {
        write::id(self)
    }

    /// The compound inside, if this is a compound.
    #[must_use]
    pub const fn as_compound(&self) -> Option<&NbtCompound> {
        if let Self::Compound(c) = self {
            Some(c)
        } else {
            None
        }
    }

    /// The string inside, if this is a string.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        if let Self::String(s) = self {
            Some(s)
        } else {
            None
        }
    }
}

impl PartialEq for Nbt {
    fn eq(&self, other: &Self) -> bool {
        // Floats compare by bits, so NaN equals itself and a round trip is exact.
        match (self, other) {
            (Self::Float(a), Self::Float(b)) => a.to_bits() == b.to_bits(),
            (Self::Double(a), Self::Double(b)) => a.to_bits() == b.to_bits(),
            (Self::Byte(a), Self::Byte(b)) => a == b,
            (Self::Short(a), Self::Short(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Long(a), Self::Long(b)) => a == b,
            (Self::ByteArray(a), Self::ByteArray(b)) => a == b,
            (Self::String(a), Self::String(b)) => a == b,
            (Self::List(a), Self::List(b)) => a == b,
            (Self::Compound(a), Self::Compound(b)) => a == b,
            (Self::IntArray(a), Self::IntArray(b)) => a == b,
            (Self::LongArray(a), Self::LongArray(b)) => a == b,
            _ => false,
        }
    }
}

impl NbtList {
    /// Makes a list.
    ///
    /// # Errors
    ///
    /// Fails if the items do not all have the same type.
    pub fn new(items: Vec<Nbt>) -> Result<Self, MixedListError> {
        let element = items.first().map_or(tag::END, Nbt::id);
        if items.iter().any(|i| i.id() != element) {
            return Err(MixedListError);
        }
        Ok(Self { element, items })
    }

    /// The items.
    #[must_use]
    pub fn items(&self) -> &[Nbt] {
        &self.items
    }
}
