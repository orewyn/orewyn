//! Base32 with the extended hex alphabet (RFC 4648 section 7), upper case.

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHIJKLMNOPQRSTUV";

/// Encodes bytes whose length is a multiple of 5, so no padding is needed.
pub(crate) fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() / 5 * 8);
    for chunk in bytes.chunks(5) {
        let mut group = [0u8; 8];
        group
            .get_mut(3..3 + chunk.len())
            .unwrap_or_default()
            .copy_from_slice(chunk);
        let bits = u64::from_be_bytes(group);
        let chars = chunk.len() * 8 / 5 + usize::from(chunk.len() * 8 % 5 != 0);
        for i in 0..chars {
            let shift = 35 - 5 * i;
            let index = usize::try_from((bits >> shift) & 31).unwrap_or(0);
            out.push(char::from(ALPHABET.get(index).copied().unwrap_or(b'0')));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::encode_hex;

    #[test]
    fn rfc_4648_vectors() {
        assert_eq!(encode_hex(b"fooba"), "CPNMUOJ1");
        assert_eq!(encode_hex(b"\0\0\0\0\0"), "00000000");
        assert_eq!(encode_hex(&[0xff; 5]), "VVVVVVVV");
    }
}
