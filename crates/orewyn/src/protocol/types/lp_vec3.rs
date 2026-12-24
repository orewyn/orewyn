//! Low-precision vectors, as entity motion is sent.

use crate::protocol::codec::{Decode, Encode, read_varint, write_varint};
use crate::protocol::error::DecodeResult;

/// A vector in 6 bytes: three 15-bit components and a scale, and more
/// scale bits in a VarInt when the scale is over 3. The zero vector is one
/// zero byte.
///
/// The type keeps the wire form, so decoding and encoding give the same
/// bytes; [`LpVec3::from_xyz`] and [`LpVec3::to_xyz`] convert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct LpVec3 {
    /// The low 48 bits: scale bits 0-1, the continuation bit 2, then x, y
    /// and z from bit 3, 18 and 33.
    bits: u64,
    /// Scale bits from bit 2 up, when the continuation bit is set.
    extra: i32,
}

const BITS_48: u64 = (1 << 48) - 1;
const CONTINUATION: u64 = 4;
const MAX_QUANTIZED: f64 = 32766.0;
const ABS_MAX: f64 = 1.717_986_918_3E10;
const ABS_MIN: f64 = 3.051_944_088_384_301E-5;

impl LpVec3 {
    /// The zero vector.
    pub const ZERO: Self = Self { bits: 0, extra: 0 };

    /// The vector from its wire bits: the low 48 bits, and the extra scale
    /// bits, used only when bit 2 is set. Canonical: a zero low byte gives
    /// the zero vector.
    #[must_use]
    pub const fn from_bits(bits: u64, extra: i32) -> Self {
        let bits = bits & BITS_48;
        if bits.trailing_zeros() >= 8 {
            return Self::ZERO;
        }
        let extra = if bits & CONTINUATION == 0 { 0 } else { extra };
        Self { bits, extra }
    }

    /// Quantizes a vector, as vanilla does (the same operations in the same
    /// order, so the bits match).
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "quantizing is lossy by design; the values are clamped first"
    )]
    pub fn from_xyz(x: f64, y: f64, z: f64) -> Self {
        let clean = |v: f64| {
            if v.is_nan() {
                0.0
            } else {
                v.clamp(-ABS_MAX, ABS_MAX)
            }
        };
        let (x, y, z) = (clean(x), clean(y), clean(z));
        let longest = x.abs().max(y.abs()).max(z.abs());
        if longest < ABS_MIN {
            return Self::ZERO;
        }
        // The ceiling is at most ABS_MAX, so it is exact in both types.
        let scale_f = longest.ceil();
        let scale = scale_f as u64;
        let pack = |v: f64| ((v / scale_f * 0.5 + 0.5) * MAX_QUANTIZED).round() as u64;
        let partial = scale & 3 != scale;
        let markers = if partial {
            (scale & 3) | CONTINUATION
        } else {
            scale
        };
        let bits = markers | (pack(x) << 3) | (pack(y) << 18) | (pack(z) << 33);
        let extra = if partial { (scale >> 2) as i32 } else { 0 };
        Self::from_bits(bits, extra)
    }

    /// The vector's components.
    #[must_use]
    pub fn to_xyz(self) -> (f64, f64, f64) {
        let low = u8::try_from(self.bits & 3).unwrap_or(0);
        let high = if self.bits & CONTINUATION == 0 {
            0.0
        } else {
            f64::from(u32::from_ne_bytes(self.extra.to_ne_bytes())) * 4.0
        };
        let scale = f64::from(low) + high;
        let unpack = |shift: u32| {
            let v = u16::try_from((self.bits >> shift) & 0x7fff).unwrap_or(0);
            (f64::from(v).min(MAX_QUANTIZED) * 2.0 / MAX_QUANTIZED - 1.0) * scale
        };
        (unpack(3), unpack(18), unpack(33))
    }

    /// The low 48 wire bits.
    #[must_use]
    pub const fn bits(self) -> u64 {
        self.bits
    }

    /// The extra scale bits.
    #[must_use]
    pub const fn extra(self) -> i32 {
        self.extra
    }
}

impl Encode for LpVec3 {
    fn encode(&self, out: &mut Vec<u8>) {
        let bytes = self.bits.to_le_bytes();
        let [lowest, middle, b2, b3, b4, b5, ..] = bytes;
        if lowest == 0 {
            out.push(0);
            return;
        }
        out.extend_from_slice(&[lowest, middle, b5, b4, b3, b2]);
        if self.bits & CONTINUATION != 0 {
            write_varint(out, self.extra);
        }
    }
}

impl Decode for LpVec3 {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let lowest = u8::decode(input)?;
        if lowest == 0 {
            return Ok(Self::ZERO);
        }
        let middle = u8::decode(input)?;
        let highest = u32::from_be_bytes(i32::decode(input)?.to_be_bytes());
        let bits = (u64::from(highest) << 16) | (u64::from(middle) << 8) | u64::from(lowest);
        let extra = if bits & CONTINUATION == 0 {
            0
        } else {
            read_varint(input)?
        };
        Ok(Self { bits, extra })
    }
}
