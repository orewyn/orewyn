//! VarInt, VarLong and length prefixes.

use super::{Decode, Encode};
use crate::protocol::error::{DecodeError, DecodeErrorKind, DecodeResult};

/// A 32-bit integer in VarInt form: 7 bits per byte, low bits first, at most 5 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct VarInt(pub i32);

/// A 64-bit integer in VarLong form: 7 bits per byte, low bits first, at most 10 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct VarLong(pub i64);

/// Writes `value` as a VarInt.
pub fn write_varint(out: &mut Vec<u8>, value: i32) {
    write_varlong_bits(out, u64::from(value.cast_unsigned()));
}

/// Reads a VarInt.
///
/// # Errors
///
/// Fails if the input ends or the VarInt is longer than 5 bytes.
pub fn read_varint(input: &mut &[u8]) -> DecodeResult<i32> {
    let bits = read_varlong_bits(input, 5)?;
    // Like vanilla, bits above 32 in the fifth byte are dropped.
    Ok(u32::try_from(bits & u64::from(u32::MAX))
        .unwrap_or(0)
        .cast_signed())
}

fn write_varlong_bits(out: &mut Vec<u8>, mut bits: u64) {
    loop {
        let byte = u8::try_from(bits & 0x7f).unwrap_or(0);
        bits >>= 7;
        if bits == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn read_varlong_bits(input: &mut &[u8], max_bytes: u32) -> DecodeResult<u64> {
    let mut value = 0u64;
    for i in 0..max_bytes {
        let byte = u8::decode(input)?;
        value |= u64::from(byte & 0x7f).checked_shl(i * 7).unwrap_or(0);
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(DecodeError::new(DecodeErrorKind::VarIntTooLong))
}

/// Reads a VarInt length and checks it against `max` and the remaining input.
///
/// `min_element_size` is the smallest number of bytes one element can take;
/// a length that cannot fit in the remaining input fails before anything is
/// allocated.
///
/// # Errors
///
/// Fails if the length is negative, over `max`, or cannot fit.
pub fn read_len(
    input: &mut &[u8],
    max: usize,
    min_element_size: usize,
    what: &'static str,
) -> DecodeResult<usize> {
    let raw = read_varint(input)?;
    let len = usize::try_from(raw)
        .map_err(|_| DecodeError::new(DecodeErrorKind::NegativeLength(raw.into())))?;
    if len > max {
        return Err(DecodeError::too_long(what, len, max));
    }
    if len.saturating_mul(min_element_size) > input.len() {
        return Err(DecodeError::end(
            len.saturating_mul(min_element_size)
                .saturating_sub(input.len()),
        ));
    }
    Ok(len)
}

/// Writes a length as a VarInt.
///
/// Lengths of orewyn values are bounded by their types, far below `i32::MAX`.
pub fn write_len(out: &mut Vec<u8>, len: usize) {
    write_varint(out, i32::try_from(len).unwrap_or(i32::MAX));
}

impl Encode for VarInt {
    fn encode(&self, out: &mut Vec<u8>) {
        write_varint(out, self.0);
    }
}

impl Decode for VarInt {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        read_varint(input).map(Self)
    }
}

impl Encode for VarLong {
    fn encode(&self, out: &mut Vec<u8>) {
        write_varlong_bits(out, self.0.cast_unsigned());
    }
}

impl Decode for VarLong {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        read_varlong_bits(input, 10).map(|b| Self(b.cast_signed()))
    }
}

impl From<i32> for VarInt {
    fn from(v: i32) -> Self {
        Self(v)
    }
}

impl From<i64> for VarLong {
    fn from(v: i64) -> Self {
        Self(v)
    }
}
