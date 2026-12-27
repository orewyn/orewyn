//! [`Tag`]: a typed data value with the types of NBT. It is for data that a generator writes and
//! that has no NBT codec of its own, such as the data of a block entity.
//!
//! The crates that can use `orewyn-protocol` turn it into NBT. The extracted data keeps it as JSON
//! in which each value names its type, such as `{"long": 5}`.

pub mod binary;
#[cfg(feature = "report")]
mod json;

use alloc::collections::BTreeMap;

use crate::world::prelude::{String, Vec};

/// Named values.
pub type Compound = BTreeMap<String, Tag>;

/// One value. The variants are the tag types of NBT.
#[derive(Debug, Clone, PartialEq)]
pub enum Tag {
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
    /// A list of values of one type.
    List(Vec<Tag>),
    /// Named values.
    Compound(Compound),
    /// An array of 32-bit integers.
    IntArray(Vec<i32>),
    /// An array of 64-bit integers.
    LongArray(Vec<i64>),
}
