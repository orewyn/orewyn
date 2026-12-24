//! The codec traits, and their implementations for primitive types.

mod containers;
mod numbers;
mod varint;

use crate::protocol::error::{DecodeError, DecodeErrorKind, DecodeResult};

pub use varint::{VarInt, VarLong, read_len, read_varint, write_len, write_varint};

/// A type that writes itself in the Java wire format.
///
/// Encoding cannot fail: every value of an orewyn protocol type is valid.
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

/// Takes `n` bytes from the front of `input`.
///
/// # Errors
///
/// Fails if fewer than `n` bytes remain.
pub fn take<'a>(input: &mut &'a [u8], n: usize) -> DecodeResult<&'a [u8]> {
    if input.len() < n {
        return Err(DecodeError::end(n.saturating_sub(input.len())));
    }
    let (head, tail) = input.split_at(n);
    *input = tail;
    Ok(head)
}

pub(crate) fn take_array<const N: usize>(input: &mut &[u8]) -> DecodeResult<[u8; N]> {
    let bytes = take(input, N)?;
    let mut out = [0; N];
    out.copy_from_slice(bytes);
    Ok(out)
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

/// The most items a decoder reserves room for before it has read them.
pub(crate) const MAX_RESERVED_ITEMS: usize = 1024;

/// The capacity to start a list with, given the count the peer claims and
/// the bytes that are left.
///
/// A count is the peer's claim: an item can be many times larger in memory
/// than on the wire, so room for `count` items is a multiple of the packet
/// size. A decoder reserves at most [`MAX_RESERVED_ITEMS`] and grows the
/// list as items arrive, so memory follows the bytes that were really sent.
#[must_use]
pub(crate) fn reserve_for(count: usize, remaining: usize) -> usize {
    count.min(remaining).min(MAX_RESERVED_ITEMS)
}

#[cfg(test)]
mod tests {
    use super::{MAX_RESERVED_ITEMS, reserve_for};

    #[test]
    fn a_claimed_count_never_reserves_more_than_the_cap() {
        assert_eq!(reserve_for(3, 100), 3);
        assert_eq!(reserve_for(100, 3), 3);
        assert_eq!(reserve_for(usize::MAX, 8 * 1024 * 1024), MAX_RESERVED_ITEMS);
    }
}
