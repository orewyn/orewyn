//! Bit sets.

use crate::protocol::codec::{Decode, Encode, read_len, take, write_len};
use crate::protocol::error::DecodeResult;

use super::BoundsError;

/// A bit set sent as a VarInt-prefixed byte array, lowest bits first, as
/// vanilla's `BitSet.toByteArray` gives it.
///
/// The type keeps the bytes as sent, so decoding and encoding give the
/// same bytes even with trailing zero bytes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct BitSet(Vec<u8>);

impl BitSet {
    /// The most bytes a bit set may have when decoded.
    pub const MAX_BYTES: usize = 524_288;

    /// Makes a bit set from its bytes, lowest bits first.
    ///
    /// # Errors
    ///
    /// Fails if there are more than [`Self::MAX_BYTES`] bytes.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, BoundsError> {
        if bytes.len() > Self::MAX_BYTES {
            return Err(BoundsError {
                what: "bit set",
                len: bytes.len(),
                max: Self::MAX_BYTES,
            });
        }
        Ok(Self(bytes))
    }

    /// The bytes, lowest bits first.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// Whether bit `i` is set.
    #[must_use]
    pub fn get(&self, i: usize) -> bool {
        self.0.get(i / 8).is_some_and(|b| b >> (i % 8) & 1 == 1)
    }
}

impl Encode for BitSet {
    fn encode(&self, out: &mut Vec<u8>) {
        write_len(out, self.0.len());
        out.extend_from_slice(&self.0);
    }
}

impl Decode for BitSet {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let len = read_len(input, Self::MAX_BYTES, 1, "bit set")?;
        Ok(Self(take(input, len)?.to_vec()))
    }
}

/// A bit set of a fixed size, sent as `BYTES` bytes, lowest bits first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FixedBitSet<const BYTES: usize>(pub [u8; BYTES]);

impl<const BYTES: usize> Default for FixedBitSet<BYTES> {
    fn default() -> Self {
        Self([0; BYTES])
    }
}

impl<const BYTES: usize> FixedBitSet<BYTES> {
    /// Whether bit `i` is set.
    #[must_use]
    pub fn get(&self, i: usize) -> bool {
        self.0.get(i / 8).is_some_and(|b| b >> (i % 8) & 1 == 1)
    }
}

impl<const BYTES: usize> Encode for FixedBitSet<BYTES> {
    fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.0);
    }
}

impl<const BYTES: usize> Decode for FixedBitSet<BYTES> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let mut out = [0; BYTES];
        out.copy_from_slice(take(input, BYTES)?);
        Ok(Self(out))
    }
}
