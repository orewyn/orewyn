//! Lists with a length prefix and a limit.

use std::ops::Deref;

use crate::protocol::codec::{Decode, Encode, read_len, reserve_for, write_len};
use crate::protocol::error::DecodeResult;

use super::{BoundsError, DEFAULT_ARRAY_MAX};

/// A list with a VarInt length prefix and at most `MAX` elements.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PrefixedVec<T, const MAX: usize = DEFAULT_ARRAY_MAX>(Vec<T>);

// Not derived: an empty list needs no default of its items.
impl<T, const MAX: usize> Default for PrefixedVec<T, MAX> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T, const MAX: usize> PrefixedVec<T, MAX> {
    /// Makes a prefixed list.
    ///
    /// # Errors
    ///
    /// Fails if `items` has more than `MAX` elements.
    pub fn new(items: Vec<T>) -> Result<Self, BoundsError> {
        if items.len() > MAX {
            return Err(BoundsError {
                what: "array",
                len: items.len(),
                max: MAX,
            });
        }
        Ok(Self(items))
    }

    /// An empty list.
    #[must_use]
    pub const fn empty() -> Self {
        Self(Vec::new())
    }

    /// Returns the inner list.
    #[must_use]
    pub fn into_vec(self) -> Vec<T> {
        self.0
    }
}

impl<T, const MAX: usize> Deref for PrefixedVec<T, MAX> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.0
    }
}

impl<T, const MAX: usize> TryFrom<Vec<T>> for PrefixedVec<T, MAX> {
    type Error = BoundsError;
    fn try_from(items: Vec<T>) -> Result<Self, BoundsError> {
        Self::new(items)
    }
}

impl<T: Encode, const MAX: usize> Encode for PrefixedVec<T, MAX> {
    fn encode(&self, out: &mut Vec<u8>) {
        write_len(out, self.0.len());
        for item in &self.0 {
            item.encode(out);
        }
    }
}

impl<T: Decode, const MAX: usize> Decode for PrefixedVec<T, MAX> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let len = read_len(input, MAX, 0, "array")?;
        let mut items = Vec::with_capacity(reserve_for(len, input.len()));
        for _ in 0..len {
            items.push(T::decode(input)?);
        }
        Ok(Self(items))
    }
}
