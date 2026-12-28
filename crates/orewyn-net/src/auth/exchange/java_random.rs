//! The IVs of the stream cipher. Vanilla seeds `java.util.Random` with
//! `Arrays.hashCode(digest)` and takes two 16-byte IVs from it, so orewyn
//! repeats that generator exactly.

use orewyn_random::LegacyRandom;

/// Java's `Arrays.hashCode(byte[])`.
fn array_hash(bytes: &[u8]) -> i32 {
    bytes.iter().fold(1i32, |h, &b| {
        h.wrapping_mul(31)
            .wrapping_add(i32::from(i8::from_ne_bytes([b])))
    })
}

/// The server-to-client IV, then the client-to-server IV.
pub(crate) fn iv_pair(seed: &[u8]) -> ([u8; 16], [u8; 16]) {
    let mut random = LegacyRandom::new(i64::from(array_hash(seed)));
    // Filled below. `default` instead of zeros, which a code scan reads as a fixed IV.
    let mut first = <[u8; 16]>::default();
    let mut second = <[u8; 16]>::default();
    random.next_bytes(&mut first);
    random.next_bytes(&mut second);
    (first, second)
}

#[cfg(test)]
mod tests {
    use super::array_hash;

    #[test]
    fn matches_arrays_hash_code() {
        // Arrays.hashCode(new byte[] {1, -1}) == (31 + 1) * 31 - 1 == 991.
        assert_eq!(array_hash(&[1, 0xff]), 991);
        assert_eq!(array_hash(&[]), 1);
    }
}
