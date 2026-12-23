//! The IVs of the stream cipher. Vanilla seeds `java.util.Random` with
//! `Arrays.hashCode(digest)` and takes two 16-byte IVs from it, so orewyn
//! repeats that generator exactly.

const MULTIPLIER: i64 = 0x5_DEEC_E66D;
const MASK: i64 = (1 << 48) - 1;

struct JavaRandom(i64);

impl JavaRandom {
    fn new(seed: i64) -> Self {
        Self((seed ^ MULTIPLIER) & MASK)
    }

    fn next_int(&mut self) -> i32 {
        self.0 = self.0.wrapping_mul(MULTIPLIER).wrapping_add(0xB) & MASK;
        // The top 32 of the 48 bits, as Java's `next(32)`.
        i32::from_ne_bytes(u32::try_from(self.0 >> 16).unwrap_or(0).to_ne_bytes())
    }

    fn next_bytes(&mut self, out: &mut [u8]) {
        for chunk in out.chunks_mut(4) {
            let bytes = self.next_int().to_le_bytes();
            chunk.copy_from_slice(bytes.get(..chunk.len()).unwrap_or_default());
        }
    }
}

/// Java's `Arrays.hashCode(byte[])`.
fn array_hash(bytes: &[u8]) -> i32 {
    bytes.iter().fold(1i32, |h, &b| {
        h.wrapping_mul(31)
            .wrapping_add(i32::from(i8::from_ne_bytes([b])))
    })
}

/// The server-to-client IV, then the client-to-server IV.
pub(crate) fn iv_pair(seed: &[u8]) -> ([u8; 16], [u8; 16]) {
    let mut random = JavaRandom::new(i64::from(array_hash(seed)));
    let mut first = [0; 16];
    let mut second = [0; 16];
    random.next_bytes(&mut first);
    random.next_bytes(&mut second);
    (first, second)
}

#[cfg(test)]
mod tests {
    use super::{JavaRandom, array_hash};

    #[test]
    fn matches_java_util_random() {
        // new java.util.Random(42).nextInt() is -1170105035, then 234785527.
        let mut r = JavaRandom::new(42);
        assert_eq!(r.next_int(), -1_170_105_035);
        assert_eq!(r.next_int(), 234_785_527);
    }

    #[test]
    fn matches_arrays_hash_code() {
        // Arrays.hashCode(new byte[] {1, -1}) == (31 + 1) * 31 - 1 == 991.
        assert_eq!(array_hash(&[1, 0xff]), 991);
        assert_eq!(array_hash(&[]), 1);
    }
}
