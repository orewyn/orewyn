//! Network NBT: binary named tags, with a nameless root.

mod mutf8;
mod named;
mod read;
mod write;

use crate::codec::{Decode, Encode};
use crate::error::{DecodeError, DecodeResult};

/// The deepest nesting of lists and compounds, as in vanilla.
pub const MAX_DEPTH: usize = 512;

/// The tag type IDs.
pub(super) mod tag {
    pub(crate) const END: u8 = 0;
    pub(crate) const BYTE: u8 = 1;
    pub(crate) const SHORT: u8 = 2;
    pub(crate) const INT: u8 = 3;
    pub(crate) const LONG: u8 = 4;
    pub(crate) const FLOAT: u8 = 5;
    pub(crate) const DOUBLE: u8 = 6;
    pub(crate) const BYTE_ARRAY: u8 = 7;
    pub(crate) const STRING: u8 = 8;
    pub(crate) const LIST: u8 = 9;
    pub(crate) const COMPOUND: u8 = 10;
    pub(crate) const INT_ARRAY: u8 = 11;
    pub(crate) const LONG_ARRAY: u8 = 12;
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
    fn id(&self) -> u8 {
        match self {
            Self::Byte(_) => tag::BYTE,
            Self::Short(_) => tag::SHORT,
            Self::Int(_) => tag::INT,
            Self::Long(_) => tag::LONG,
            Self::Float(_) => tag::FLOAT,
            Self::Double(_) => tag::DOUBLE,
            Self::ByteArray(_) => tag::BYTE_ARRAY,
            Self::String(_) => tag::STRING,
            Self::List(_) => tag::LIST,
            Self::Compound(_) => tag::COMPOUND,
            Self::IntArray(_) => tag::INT_ARRAY,
            Self::LongArray(_) => tag::LONG_ARRAY,
        }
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

impl NbtCompound {
    /// An empty compound.
    #[must_use]
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// Sets `name` to `value`, replacing an earlier value with that name.
    pub fn insert(&mut self, name: impl Into<String>, value: Nbt) {
        let name = name.into();
        if let Some(slot) = self.0.iter_mut().find(|(n, _)| *n == name) {
            slot.1 = value;
        } else {
            self.0.push((name, value));
        }
    }

    /// Builder form of [`Self::insert`].
    #[must_use]
    pub fn with(mut self, name: impl Into<String>, value: Nbt) -> Self {
        self.insert(name, value);
        self
    }

    /// The value with this name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Nbt> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// The value with this name, to change in place.
    pub fn get_mut(&mut self, name: &str) -> Option<&mut Nbt> {
        self.0.iter_mut().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// Takes the value with this name out. The other entries keep their order.
    pub fn remove(&mut self, name: &str) -> Option<Nbt> {
        let at = self.0.iter().position(|(n, _)| n == name)?;
        Some(self.0.remove(at).1)
    }

    /// The entries in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Nbt)> {
        self.0.iter().map(|(n, v)| (n.as_str(), v))
    }
}

/// Network NBT: a tag type, then the payload. No root name.
impl Encode for Nbt {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.id());
        self.write_payload(out);
    }
}

impl Decode for Nbt {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let id = u8::decode(input)?;
        if id == tag::END {
            return Err(DecodeError::malformed("NBT", "root is an end tag"));
        }
        read::read_payload(id, input)
    }
}

/// Network NBT that may be absent: an end tag means absent.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OptionalNbt(pub Option<Nbt>);

impl Encode for OptionalNbt {
    fn encode(&self, out: &mut Vec<u8>) {
        match &self.0 {
            Some(nbt) => nbt.encode(out),
            None => out.push(tag::END),
        }
    }
}

impl Decode for OptionalNbt {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let id = u8::decode(input)?;
        if id == tag::END {
            return Ok(Self(None));
        }
        read::read_payload(id, input).map(|n| Self(Some(n)))
    }
}

/// An NBT compound as the root of network NBT.
impl Encode for NbtCompound {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(tag::COMPOUND);
        self.write_payload(out);
    }
}

impl Decode for NbtCompound {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        match Nbt::decode(input)? {
            Nbt::Compound(c) => Ok(c),
            _ => Err(DecodeError::malformed("NBT", "root is not a compound")),
        }
    }
}
