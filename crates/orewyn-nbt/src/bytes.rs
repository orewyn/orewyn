//! Taking bytes from the front of a slice, and the limits of what a decoder reserves.

use alloc::vec::Vec;

use crate::error::{DecodeError, DecodeResult};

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

/// Takes `N` bytes from the front of `input`, as an array.
///
/// # Errors
///
/// Fails if fewer than `N` bytes remain.
pub fn take_array<const N: usize>(input: &mut &[u8]) -> DecodeResult<[u8; N]> {
    let bytes = take(input, N)?;
    let mut out = [0; N];
    out.copy_from_slice(bytes);
    Ok(out)
}

/// Appends the length of an array or a list as NBT holds it. What is written was built in
/// memory, far below `i32::MAX` items.
pub fn write_length(n: usize, out: &mut Vec<u8>) {
    out.extend(i32::try_from(n).unwrap_or(i32::MAX).to_be_bytes());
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
pub fn reserve_for(count: usize, remaining: usize) -> usize {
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
