//! Bit sets.

use crate::codec::{Decode, Encode, read_len, take, write_len};
use crate::error::DecodeResult;

use super::BoundsError;

/// A bit set sent as a VarInt-prefixed array of longs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct BitSet(Vec<u64>);

impl BitSet {
    /// The most longs a bit set may have when decoded.
    pub const MAX_LONGS: usize = 65_536;

    /// Makes a bit set from its longs, lowest bits first.
    ///
    /// # Errors
    ///
    /// Fails if there are more than [`Self::MAX_LONGS`] longs.
    pub fn from_longs(longs: Vec<u64>) -> Result<Self, BoundsError> {
        if longs.len() > Self::MAX_LONGS {
            return Err(BoundsError {
                what: "bit set",
                len: longs.len(),
                max: Self::MAX_LONGS,
            });
        }
        Ok(Self(longs))
    }

    /// The longs, lowest bits first.
    #[must_use]
    pub fn longs(&self) -> &[u64] {
        &self.0
    }

    /// Whether bit `i` is set.
    #[must_use]
    pub fn get(&self, i: usize) -> bool {
        self.0.get(i / 64).is_some_and(|l| l >> (i % 64) & 1 == 1)
    }
}

impl Encode for BitSet {
    fn encode(&self, out: &mut Vec<u8>) {
        write_len(out, self.0.len());
        for l in &self.0 {
            l.encode(out);
        }
    }
}

impl Decode for BitSet {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let len = read_len(input, Self::MAX_LONGS, 8, "bit set")?;
        let mut longs = Vec::with_capacity(len);
        for _ in 0..len {
            longs.push(u64::decode(input)?);
        }
        Ok(Self(longs))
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
