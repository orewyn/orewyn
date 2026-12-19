//! AES-128/CFB8 with the shared secret as key and IV, as Java Edition uses.

use aes::cipher::KeyIvInit;

type Enc = cfb8::Encryptor<aes::Aes128>;
type Dec = cfb8::Decryptor<aes::Aes128>;

/// The encrypting half.
pub struct Encrypt(Enc);

/// The decrypting half.
pub struct Decrypt(Dec);

/// Makes both halves from the 16-byte shared secret.
#[must_use]
pub fn pair(secret: &[u8; 16]) -> (Encrypt, Decrypt) {
    (
        Encrypt(Enc::new(secret.into(), secret.into())),
        Decrypt(Dec::new(secret.into(), secret.into())),
    )
}

impl Encrypt {
    /// Encrypts `buf` in place, continuing the stream.
    pub fn apply(&mut self, buf: &mut [u8]) {
        self.0.encrypt(buf);
    }
}

impl Decrypt {
    /// Decrypts `buf` in place, continuing the stream.
    pub fn apply(&mut self, buf: &mut [u8]) {
        self.0.decrypt(buf);
    }
}
