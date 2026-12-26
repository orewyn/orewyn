//! The comparison of bytes that `runtime` gives a plugin as `memcmp`, eight at a time.

use core::ffi::c_int;

/// Compares two byte ranges as `memcmp` does: the sign of the result is the order of the first
/// bytes that differ.
///
/// It works on pointers, because a comparison of slices would call `memcmp` again.
///
/// # Safety
///
/// `a` and `b` must be valid for reads of `len` bytes.
pub(super) unsafe fn bytes(a: *const u8, b: *const u8, len: usize) -> c_int {
    let mut at = 0;
    if let Some(last) = len.checked_sub(8) {
        while at < last {
            // SAFETY: `at + 8` is below `len`.
            let found = unsafe { word(a.add(at), b.add(at)) };
            if found != 0 {
                return found;
            }
            at += 8;
        }
        // The last eight bytes, of which some may have been compared: those are equal.
        // SAFETY: `last + 8` is `len`.
        return unsafe { word(a.add(last), b.add(last)) };
    }
    if let Some(last) = len.checked_sub(4) {
        // Four to seven bytes: the first four and the last four hold all of them.
        // SAFETY: `last + 4` is `len`.
        return unsafe { order(half(a, last), half(b, last)) };
    }
    while at < len {
        // SAFETY: `at` is below `len`.
        let (left, right) = unsafe { (a.add(at).read(), b.add(at).read()) };
        if left != right {
            return c_int::from(left) - c_int::from(right);
        }
        at += 1;
    }
    0
}

/// The order of the eight bytes at `a` and at `b`.
///
/// # Safety
///
/// `a` and `b` must be valid for reads of eight bytes.
unsafe fn word(a: *const u8, b: *const u8) -> c_int {
    // SAFETY: the caller guarantees both reads, and an unaligned read needs no alignment.
    unsafe {
        order(
            a.cast::<u64>().read_unaligned(),
            b.cast::<u64>().read_unaligned(),
        )
    }
}

/// The four bytes at `at`, then the four at `at + last`, as they would lie in memory.
///
/// # Safety
///
/// `at` must be valid for reads of `last + 4` bytes.
unsafe fn half(at: *const u8, last: usize) -> u64 {
    let mut both = [0; 8];
    // SAFETY: the caller guarantees both reads, and `both` holds eight bytes.
    unsafe {
        at.copy_to_nonoverlapping(both.as_mut_ptr(), 4);
        at.add(last)
            .copy_to_nonoverlapping(both.as_mut_ptr().add(4), 4);
    }
    u64::from_ne_bytes(both)
}

/// The order of eight bytes in memory: the first one that differs decides.
fn order(a: u64, b: u64) -> c_int {
    if a == b {
        return 0;
    }
    // The first byte must be the highest one.
    if u64::from_be(a) < u64::from_be(b) {
        -1
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;
    use core::cmp::Ordering;

    /// The simple form: byte by byte.
    fn simple(a: &[u8], b: &[u8]) -> Ordering {
        let differs = a.iter().zip(b).find(|(x, y)| x != y);
        differs.map_or(Ordering::Equal, |(x, y)| x.cmp(y))
    }

    fn check(a: &[u8], b: &[u8]) {
        assert_eq!(a.len(), b.len());
        // SAFETY: both ranges hold as many bytes.
        let found = unsafe { super::bytes(a.as_ptr(), b.as_ptr(), a.len()) };
        assert_eq!(found.cmp(&0), simple(a, b), "{a:?} and {b:?}");
    }

    #[test]
    fn every_length_alignment_and_place_of_a_difference_gives_the_order_of_the_simple_form() {
        let left: Vec<u8> = (0..56).map(|i| 0x7e + i % 4).collect();
        for length in 0..40 {
            for (from, other) in (0..8).flat_map(|x| (0..8).map(move |y| (x, y))) {
                let a = &left[from..from + length];
                let mut right = alloc::vec![0; other];
                right.extend_from_slice(a);
                check(a, &right[other..]);
                for at in 0..length {
                    for change in [1, 0x80, 0xff] {
                        let old = right[other + at];
                        right[other + at] = old.wrapping_add(change);
                        // A later difference the other way round must not count.
                        let end = right.len() - 1;
                        let last = right[end];
                        if other + at < end {
                            right[end] = last.wrapping_sub(change);
                        }
                        check(a, &right[other..]);
                        right[end] = last;
                        right[other + at] = old;
                    }
                }
            }
        }
    }
}
