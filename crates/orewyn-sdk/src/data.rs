//! Typed values that a plugin stores on items, worlds, chunks, blocks, players and entities of
//! plugins, where they are saved with their owner.
//!
//! A key is `<plugin ID>/<name>`, such as `acme:kit/owner`. A value is a [`DataValue`].
//! Items take them with [`Item::with_data`](crate::items::Item::with_data). Worlds, chunks,
//! blocks, players, named by UUID and online or not, and entities, named by [`EntityName`],
//! need `host:data/read`, `host:data/write` and a world-aware plugin world.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! # #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
//! fn claim(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
//!     let owner = ctx.block_data(world, [0, 64, 0])?;
//!     if owner.get("acme:claims/owner").is_none() {
//!         ctx.set_block_data(world, [0, 64, 0], "acme:claims/owner", "Ann")?;
//!     }
//!     Ok(())
//! }
//! # #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
//! # const _: fn(&mut Ctx, WorldHandle) -> Result<(), Error> = claim;
//! ```

#[cfg(orewyn_worlds)]
mod calls;

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::world::tag::Tag;

#[cfg(orewyn_worlds)]
pub use calls::{Data, EntityName};

/// One stored value.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum DataValue {
    /// Yes or no.
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A decimal number.
    Float(f64),
    /// A text.
    Text(String),
    /// Bytes.
    Bytes(Vec<u8>),
    /// Values in order. They need not be of one kind.
    List(Vec<Self>),
    /// Named values.
    Group(BTreeMap<String, Self>),
}

impl DataValue {
    /// The boolean, or `None` for another kind of value.
    #[must_use]
    pub const fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(v) => Some(*v),
            _ => None,
        }
    }

    /// The whole number.
    #[must_use]
    pub const fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(v) => Some(*v),
            _ => None,
        }
    }

    /// The decimal number.
    #[must_use]
    pub const fn as_float(&self) -> Option<f64> {
        match self {
            Self::Float(v) => Some(*v),
            _ => None,
        }
    }

    /// The text.
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(v) => Some(v),
            _ => None,
        }
    }

    /// The bytes.
    #[must_use]
    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Bytes(v) => Some(v),
            _ => None,
        }
    }

    /// The list.
    #[must_use]
    pub fn as_list(&self) -> Option<&[Self]> {
        match self {
            Self::List(v) => Some(v),
            _ => None,
        }
    }

    /// The group.
    #[must_use]
    pub const fn as_group(&self) -> Option<&BTreeMap<String, Self>> {
        match self {
            Self::Group(v) => Some(v),
            _ => None,
        }
    }

    /// The NBT of the value.
    pub(crate) fn to_tag(&self) -> Tag {
        match self {
            Self::Bool(v) => Tag::Byte(i8::from(*v)),
            Self::Int(v) => Tag::Long(*v),
            Self::Float(v) => Tag::Double(*v),
            Self::Text(v) => Tag::String(v.clone()),
            Self::Bytes(v) => Tag::ByteArray(v.iter().map(|b| b.cast_signed()).collect()),
            Self::List(v) => Tag::List(v.iter().map(Self::to_tag).collect()),
            Self::Group(v) => {
                Tag::Compound(v.iter().map(|(k, v)| (k.clone(), v.to_tag())).collect())
            }
        }
    }

    /// The value of NBT. It is `None` for a kind that [`DataValue`] does not hold.
    pub(crate) fn from_tag(tag: &Tag) -> Option<Self> {
        Some(match tag {
            Tag::Byte(v) => Self::Bool(*v != 0),
            Tag::Short(v) => Self::Int((*v).into()),
            Tag::Int(v) => Self::Int((*v).into()),
            Tag::Long(v) => Self::Int(*v),
            Tag::Float(v) => Self::Float((*v).into()),
            Tag::Double(v) => Self::Float(*v),
            Tag::String(v) => Self::Text(v.clone()),
            Tag::ByteArray(v) => Self::Bytes(v.iter().map(|b| b.cast_unsigned()).collect()),
            Tag::List(v) => Self::List(v.iter().map(Self::from_tag).collect::<Option<_>>()?),
            Tag::Compound(v) => Self::Group(
                v.iter()
                    .map(|(k, v)| Some((k.clone(), Self::from_tag(v)?)))
                    .collect::<Option<_>>()?,
            ),
            Tag::IntArray(_) | Tag::LongArray(_) => return None,
        })
    }
}

macro_rules! from {
    ($($from:ty => $variant:ident),*) => {$(
        impl From<$from> for DataValue {
            fn from(v: $from) -> Self {
                Self::$variant(v.into())
            }
        }
    )*};
}

from!(
    bool => Bool,
    i32 => Int,
    u32 => Int,
    i64 => Int,
    f64 => Float,
    &str => Text,
    String => Text,
    Vec<u8> => Bytes,
    Vec<DataValue> => List,
    BTreeMap<String, DataValue> => Group
);

#[cfg(test)]
mod tests {
    use super::*;
    use orewyn_shared::world::tag::Compound;

    /// Through the bytes, which wrap a mixed list once, as vanilla does (#2562).
    fn there_and_back(value: &DataValue) {
        let root = Compound::from([(String::from("v"), value.to_tag())]);
        let bytes = orewyn_nbt::file::write_unnamed(&root);
        let mixed = bytes.windows(8).any(|w| w == [10, 0, 0, 10, 0, 0, 4, 0]);
        assert!(!mixed, "wrapped twice: {bytes:?}");
        let read = orewyn_nbt::file::read_unnamed(&bytes).ok();
        assert_eq!(
            read.as_ref()
                .and_then(|r| r.get("v"))
                .and_then(DataValue::from_tag),
            Some(value.clone()),
            "{value:?}"
        );
    }

    #[test]
    fn each_kind_of_value_reads_back() {
        let wrapped = DataValue::Group(BTreeMap::from([(String::new(), 1.into())]));
        for value in [
            true.into(),
            (-7).into(),
            1.5.into(),
            "text".into(),
            alloc::vec![0_u8, 255].into(),
            DataValue::List(Vec::new()),
            DataValue::List(alloc::vec![1.into(), "a".into()]),
            DataValue::List(alloc::vec![wrapped.clone(), wrapped.clone()]),
            wrapped,
        ] {
            there_and_back(&value);
        }
    }
}
