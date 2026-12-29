//! The codec traits, and their implementations for primitive types.

mod containers;
mod numbers;
mod varint;

use crate::wire::error::{DecodeError, DecodeErrorKind, DecodeResult};

pub(crate) use orewyn_nbt::take_array;
pub use orewyn_nbt::{reserve_for, take};
pub use varint::{VarInt, VarLong, read_len, read_varint, write_len, write_varint};

/// A type that writes itself in the Java wire format.
///
/// Encoding cannot fail: every value of an Orewyn protocol type is valid.
pub trait Encode {
    /// Appends the wire form of `self` to `out`.
    fn encode(&self, out: &mut Vec<u8>);
}

/// A type that reads itself from the Java wire format.
///
/// `decode` never panics and checks every length against a limit before it
/// allocates. On success it advances `input` past the bytes it read.
pub trait Decode: Sized {
    /// Reads a value from the front of `input`.
    ///
    /// # Errors
    ///
    /// Returns a [`DecodeError`] if the bytes are not a valid value.
    fn decode(input: &mut &[u8]) -> DecodeResult<Self>;
}

/// Decodes a whole packet body: `T` must use every byte.
///
/// # Errors
///
/// Fails if `T` fails or bytes are left over.
pub fn decode_exact<T: Decode>(mut input: &[u8]) -> DecodeResult<T> {
    let value = T::decode(&mut input)?;
    if input.is_empty() {
        Ok(value)
    } else {
        Err(DecodeError::new(DecodeErrorKind::TrailingBytes(
            input.len(),
        )))
    }
}

/// Encodes a value into a new buffer.
#[must_use]
pub fn encode_to_vec<T: Encode + ?Sized>(value: &T) -> Vec<u8> {
    let mut out = Vec::new();
    value.encode(&mut out);
    out
}
