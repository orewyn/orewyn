//! Block positions and angles.

use crate::protocol::codec::{Decode, Encode};
use crate::protocol::error::DecodeResult;

use super::BoundsError;

/// A block position, packed into 64 bits: x and z in 26 bits, y in 12 bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Position {
    x: i32,
    y: i32,
    z: i32,
}

impl Position {
    /// The smallest and largest x and z.
    pub const XZ_RANGE: (i32, i32) = (-(1 << 25), (1 << 25) - 1);
    /// The smallest and largest y.
    pub const Y_RANGE: (i32, i32) = (-(1 << 11), (1 << 11) - 1);

    /// Makes a position.
    ///
    /// # Errors
    ///
    /// Fails if a coordinate does not fit in its bits.
    pub fn new(x: i32, y: i32, z: i32) -> Result<Self, BoundsError> {
        let in_xz = |v: i32| (Self::XZ_RANGE.0..=Self::XZ_RANGE.1).contains(&v);
        if !in_xz(x) || !in_xz(z) || !(Self::Y_RANGE.0..=Self::Y_RANGE.1).contains(&y) {
            return Err(BoundsError {
                what: "position",
                len: 0,
                max: 0,
            });
        }
        Ok(Self { x, y, z })
    }

    /// The x coordinate.
    #[must_use]
    pub const fn x(self) -> i32 {
        self.x
    }

    /// The y coordinate.
    #[must_use]
    pub const fn y(self) -> i32 {
        self.y
    }

    /// The z coordinate.
    #[must_use]
    pub const fn z(self) -> i32 {
        self.z
    }

    const fn to_bits(self) -> i64 {
        let x = (self.x as i64) & 0x3ff_ffff;
        let z = (self.z as i64) & 0x3ff_ffff;
        let y = (self.y as i64) & 0xfff;
        (x << 38) | (z << 12) | y
    }

    fn from_bits(v: i64) -> Self {
        // Arithmetic shifts sign-extend each field; the results fit in i32.
        let x = i32::try_from(v >> 38).unwrap_or(0);
        let y = i32::try_from((v << 52) >> 52).unwrap_or(0);
        let z = i32::try_from((v << 26) >> 38).unwrap_or(0);
        Self { x, y, z }
    }
}

impl Encode for Position {
    fn encode(&self, out: &mut Vec<u8>) {
        self.to_bits().encode(out);
    }
}

impl Decode for Position {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        i64::decode(input).map(Self::from_bits)
    }
}

/// A rotation in steps of 1/256 of a full turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Angle(pub u8);

impl Encode for Angle {
    fn encode(&self, out: &mut Vec<u8>) {
        self.0.encode(out);
    }
}

impl Decode for Angle {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        u8::decode(input).map(Self)
    }
}
