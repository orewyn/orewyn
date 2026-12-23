//! Bounded strings and collections, identifiers, positions and bit sets.

mod bitset;
mod bytes;
mod identifier;
mod lp_vec3;
mod move_delta;
mod position;
mod string;
mod vec;

pub use bitset::{BitSet, FixedBitSet};
pub use bytes::{PrefixedBytes, RestBytes};
pub use identifier::Identifier;
pub use lp_vec3::LpVec3;
pub use move_delta::{Delta, DeltaStep, MoveDelta, Movement};
pub use position::{Angle, Position};
pub use string::{BoundedString, read_str, write_str};
pub use vec::PrefixedVec;

/// The default element limit of a prefixed array without an explicit maximum.
pub const DEFAULT_ARRAY_MAX: usize = 1_048_576;

/// A value was outside the bounds of its type.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{what}: {len} is over the limit {max}")]
pub struct BoundsError {
    /// The type.
    pub what: &'static str,
    /// The length given.
    pub len: usize,
    /// The limit.
    pub max: usize,
}
