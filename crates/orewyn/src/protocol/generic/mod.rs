//! Generic wire shapes that the schema combines: ID-or-inline, either,
//! ID sets, component patches and length-prefixed values.

mod lists;
mod prefixed;

pub use lists::{Chained, Masked, MaskedVec, Terminated};
pub use prefixed::{Delimited, LengthPrefixed, TaggedUnion};

use crate::protocol::codec::{
    Decode, Encode, read_len, read_varint, reserve_for, write_len, write_varint,
};
use crate::protocol::error::{DecodeError, DecodeResult};
use crate::protocol::types::{DEFAULT_ARRAY_MAX, Identifier};

/// A registry ID, or a value sent inline. On the wire: a VarInt; 0 means an
/// inline value follows, n means registry ID n - 1.
#[derive(Debug, Clone, PartialEq)]
pub enum IdOr<T> {
    /// An ID in the registry.
    Id(i32),
    /// A value sent inline.
    Inline(T),
}

impl<T: Encode> Encode for IdOr<T> {
    fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Self::Id(id) => write_varint(out, id.saturating_add(1)),
            Self::Inline(v) => {
                write_varint(out, 0);
                v.encode(out);
            }
        }
    }
}

impl<T: Decode> Decode for IdOr<T> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        match read_varint(input)? {
            0 => T::decode(input).map(Self::Inline),
            n if n > 0 => Ok(Self::Id(n.saturating_sub(1))),
            n => Err(DecodeError::invalid("registry ID", n)),
        }
    }
}

/// One of two values. On the wire: a boolean, true for `Left`.
#[derive(Debug, Clone, PartialEq)]
pub enum Either<A, B> {
    /// The first kind (sent after `true`).
    Left(A),
    /// The second kind (sent after `false`).
    Right(B),
}

impl<A: Encode, B: Encode> Encode for Either<A, B> {
    fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Self::Left(a) => {
                true.encode(out);
                a.encode(out);
            }
            Self::Right(b) => {
                false.encode(out);
                b.encode(out);
            }
        }
    }
}

impl<A: Decode, B: Decode> Decode for Either<A, B> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        if bool::decode(input)? {
            A::decode(input).map(Self::Left)
        } else {
            B::decode(input).map(Self::Right)
        }
    }
}

/// A set of registry entries: a tag, or a list of IDs. On the wire: a
/// VarInt; 0 means a tag name follows, n means n - 1 IDs follow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdSet {
    /// A registry tag.
    Tag(Identifier),
    /// Registry IDs.
    Ids(Vec<i32>),
}

impl Encode for IdSet {
    fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Self::Tag(tag) => {
                write_varint(out, 0);
                tag.encode(out);
            }
            Self::Ids(ids) => {
                write_len(out, ids.len().saturating_add(1));
                for id in ids {
                    write_varint(out, *id);
                }
            }
        }
    }
}

impl Decode for IdSet {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let n = read_len(input, DEFAULT_ARRAY_MAX.saturating_add(1), 0, "ID set")?;
        if n == 0 {
            return Identifier::decode(input).map(Self::Tag);
        }
        let len = n.saturating_sub(1);
        if len > input.len() {
            return Err(DecodeError::too_long("ID set", len, input.len()));
        }
        let mut ids = Vec::with_capacity(len);
        for _ in 0..len {
            ids.push(read_varint(input)?);
        }
        Ok(Self::Ids(ids))
    }
}

/// Added and removed entries, such as a data component patch. On the wire:
/// the count of each, then the added entries, then the removed entries.
#[derive(Debug, Clone, PartialEq)]
pub struct Patch<A, R> {
    /// Added entries.
    pub added: Vec<A>,
    /// Removed entries.
    pub removed: Vec<R>,
}

impl<A, R> Patch<A, R> {
    /// An empty patch.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            added: Vec::new(),
            removed: Vec::new(),
        }
    }
}

impl<A, R> Default for Patch<A, R> {
    fn default() -> Self {
        Self::empty()
    }
}

/// The most entries in a patch, as vanilla caps its map.
const PATCH_MAX: usize = 65_536;

impl<A: Encode, R: Encode> Encode for Patch<A, R> {
    fn encode(&self, out: &mut Vec<u8>) {
        write_len(out, self.added.len());
        write_len(out, self.removed.len());
        for a in &self.added {
            a.encode(out);
        }
        for r in &self.removed {
            r.encode(out);
        }
    }
}

impl<A: Decode, R: Decode> Decode for Patch<A, R> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let added_len = read_len(input, PATCH_MAX, 0, "patch additions")?;
        let removed_len = read_len(input, PATCH_MAX, 0, "patch removals")?;
        let mut added = Vec::with_capacity(reserve_for(added_len, input.len()));
        for _ in 0..added_len {
            added.push(A::decode(input)?);
        }
        let mut removed = Vec::with_capacity(reserve_for(removed_len, input.len()));
        for _ in 0..removed_len {
            removed.push(R::decode(input)?);
        }
        Ok(Self { added, removed })
    }
}
