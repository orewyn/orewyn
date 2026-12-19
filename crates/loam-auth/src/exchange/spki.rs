//! The X.509 `SubjectPublicKeyInfo` form of an X25519 public key, which is
//! what Java's `PublicKey.getEncoded()` returns and the login packets carry.

/// The DER header: SEQUENCE { SEQUENCE { OID 1.3.101.110 }, BIT STRING (33 bytes) }.
const PREFIX: [u8; 12] = [
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x6e, 0x03, 0x21, 0x00,
];

/// Wraps a raw 32-byte key.
#[must_use]
pub fn encode(key: &[u8; 32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(44);
    out.extend_from_slice(&PREFIX);
    out.extend_from_slice(key);
    out
}

/// Unwraps a key. DER is canonical, so any other bytes are not an X25519 key.
#[must_use]
pub fn decode(bytes: &[u8]) -> Option<[u8; 32]> {
    bytes.strip_prefix(&PREFIX)?.try_into().ok()
}
