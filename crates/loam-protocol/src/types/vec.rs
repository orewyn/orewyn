//! Lists with a length prefix and a limit.

use std::ops::Deref;

use crate::codec::{Decode, Encode, read_len, write_len};
use crate::error::DecodeResult;

use super::{BoundsError, DEFAULT_ARRAY_MAX};

/// A list with a VarInt length prefix and at most `MAX` elements.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct PrefixedVec<T, const MAX: usize = DEFAULT_ARRAY_MAX>(Vec<T>);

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
        // Never reserve more than the input could hold.
        let mut items = Vec::with_capacity(len.min(input.len()));
        for _ in 0..len {
            items.push(T::decode(input)?);
        }
        Ok(Self(items))
    }
}
