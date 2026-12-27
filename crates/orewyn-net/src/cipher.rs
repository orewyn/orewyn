//! AES-128/CFB8 stream encryption, with its own key and IV in each direction.

use aes::cipher::KeyIvInit;

type Enc = cfb8::Encryptor<aes::Aes128>;
type Dec = cfb8::Decryptor<aes::Aes128>;

/// The key and IV of one direction.
#[derive(Clone, PartialEq, Eq)]
pub struct StreamKey {
    /// The AES-128 key.
    pub key: [u8; 16],
    /// The initial vector.
    pub iv: [u8; 16],
}

impl std::fmt::Debug for StreamKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StreamKey(..)")
    }
}

/// The keys of both directions, as seen from one end of the connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamKeys {
    /// For bytes this end sends.
    pub outbound: StreamKey,
    /// For bytes this end receives.
    pub inbound: StreamKey,
}

/// The encrypting half.
pub(crate) struct Encrypt(Enc);

/// The decrypting half.
pub(crate) struct Decrypt(Dec);

/// Makes both halves.
pub(crate) fn pair(keys: &StreamKeys) -> (Encrypt, Decrypt) {
    let (o, i) = (&keys.outbound, &keys.inbound);
    (
        Encrypt(Enc::new(&o.key.into(), &o.iv.into())),
        Decrypt(Dec::new(&i.key.into(), &i.iv.into())),
    )
}

impl Encrypt {
    /// Encrypts `buf` in place, continuing the stream.
    pub(crate) fn apply(&mut self, buf: &mut [u8]) {
        self.0.encrypt(buf);
    }
}

impl Decrypt {
    /// Decrypts `buf` in place, continuing the stream.
    pub(crate) fn apply(&mut self, buf: &mut [u8]) {
        self.0.decrypt(buf);
    }
}
