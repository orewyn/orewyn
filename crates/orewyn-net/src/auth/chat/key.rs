//! The chat session of a player and the two signatures over it: Mojang's on
//! the key, and the player's on each message.

use aws_lc_rs::signature::{
    RSA_PKCS1_2048_8192_SHA1_FOR_LEGACY_USE_ONLY, RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey,
};
use uuid::Uuid;

use super::{Body, Link, Signature, signed_data};

/// A chat session whose key Mojang signed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatSession {
    /// The ID that the player gave the session.
    pub id: Uuid,
    /// When the key stops being valid, in milliseconds since 1970.
    pub expires_at: i64,
    /// The player's public key, as X.509 `SubjectPublicKeyInfo` in DER.
    pub key: Vec<u8>,
}

impl ChatSession {
    /// Whether `signature` is this session's key over the message.
    pub(super) fn signed(&self, link: &Link, body: &Body<'_>, signature: &Signature) -> bool {
        rsa_sha256_signed(&self.key, &signed_data(link, body), signature)
    }
}

/// Whether `signature` is an RSA PKCS#1 v1.5 SHA-256 signature of `message`
/// by `key`, as a player signs chat. `key` is an `RSAPublicKey` or a
/// `SubjectPublicKeyInfo` in DER, of 2048 to 8192 bits.
#[must_use]
pub fn rsa_sha256_signed(key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, key)
        .verify(message, signature)
        .is_ok()
}

/// Whether one of Mojang's `service_keys` signed `key` as the chat key of
/// `player` until `expires_at`. SHA-1 is what Mojang signs with.
#[must_use]
pub fn session_key_is_signed(
    service_keys: &[Vec<u8>],
    player: Uuid,
    expires_at: i64,
    key: &[u8],
    signature: &[u8],
) -> bool {
    let expiry = expires_at.to_be_bytes();
    let signed = [player.as_bytes().as_slice(), &expiry, key].concat();
    service_keys.iter().any(|service| {
        UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA1_FOR_LEGACY_USE_ONLY, service)
            .verify(&signed, signature)
            .is_ok()
    })
}

#[cfg(test)]
mod tests {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use uuid::Uuid;

    use super::session_key_is_signed;

    // Made with `openssl genrsa 4096` and `openssl dgst -sha1 -sign` over the
    // player, the expiry and the bytes `player key`.
    const SERVICE_KEY: &str = "
MIICIjANBgkqhkiG9w0BAQEFAAOCAg8AMIICCgKCAgEAtQQBWoDsZo4qR3kurECUwGhI2NEAHegB9jU71q6Mx21BMMVE3drK
IuCLFB5sNNcAlkfKacFMS+uVAvAjVvi6Sr82PvA/ecoatJ2seB8+Ae4den8+PvZB2A/zdrn9mhnHRNAp9G556m3zw05yt9i6
F9yvN6MZgXJJvwd8TUvGOZeuWLwdKAoFyXW/wxvDuUU+ouv87OzUGkip7WZTyisOAN6m56ORLgX7aFc+xXVO0g/3IeSaUBoX
4TXhvnSGGOcPZ5fTVHxWo2Svxaj2XEXW+wHGBqQXsd5F0aoxz6lYZePhgqo5EI06XJI4a6srQmiDb8rlUU8aF8vrd3uHoi0f
D/xJ4BfJM1RpjBKoEsmBcpQ8u1WgCwd7jOXwazptM4IMi/kcBt/M6TI7chrQlLl7LeGx0Xith2pVkvy+4JIPu2Ef23yiHSJO
LG1LyMMRI9XgIrVDhaxTd4IB3VCVpb5UdAPGTy0NLlN/Go+hhd31aLrwbxZNhVHrXq+f4eAnr2E8tcLC5dlCRj98GMUIuDbz
dS3PP/HSilPKcnrB5AbKPmxcTdQdt0Afe0qeKZFIunnpquzht5DRKbpYrrIshhD+A2yqfEgNxGiGQO2/QBkclCZsLe7KGn/6
f2pJY8iNdF5TNEBcW/0YEvDpLVdumxTN5Y0O6ai2Ex/3zUZuBvKPb5kCAwEAAQ==
";
    const SIGNATURE: &str = "
d0kP9nLvAaq1bu2OYbpdshMFBkEKtlu+GHB/eATjX3nQGfRiUCOWWXx1L3NIBi5o6k5qSDw+f2QW81ORnDI1G2GOQk4ZqgIS
JGznCgjwYU70Vy4JXTuRYd+gFQszZ74TB+3LWGZdeFm73FOxTftOiDT6DoMIRMrBtO9uagFSYKxIhicQAZjdVJaVz5LwSpvP
reIR38EsWuE+BIVGNrwAOcTrlA96O1n8mWLj4TrQ5IBfaVXAg5aN2/da+jFJE57AuMz82ig8dsHsMcbb0y7Yyv0iOTu6Il+y
IbHzPrGG4s31jw5chQDMDuUaho5UD7Oxl1znQZpo8bCf0SP62o/EamcWARqKXNJyW8uPKX0j9CP1V51CfcCoxoKRwSYRt/fc
0BSOxMqvPqGUSZYa99fHK0yEZ3tAKgNvVOkvokKW37B/UsczG9cfW8npFLMIBoVq7kf2HLkLRdn0/qCJ6M/nIAK0l2zXIaEo
VeFdsF6K+fgw5pReOR58o1C69VXaREO5QobipXGm394pRO1EcwFMa78seFbq+5w/DwADIp5fDQWLXsW34s6qj+IR4QuCt8PF
ZjpRHdL1HarmeLZ7jBcJmMWV6n9oUlNR9pjhrAJQKtgeb7u1RLGNlyFJsEX8lW1p+1SGuoPFq6Qxd72G5esnANIBTf6W9fdr
dDo6Ibx+mGc=
";
    const PLAYER: Uuid = Uuid::from_u128(0x0011_2233_4455_6677_8899_aabb_ccdd_eeff);
    const EXPIRES_AT: i64 = 1_800_000_000_000;

    fn decode(text: &str) -> Vec<u8> {
        STANDARD.decode(text.replace('\n', "")).unwrap()
    }

    #[test]
    fn a_key_that_a_service_key_signed_is_taken_and_no_other() {
        let keys = [b"not a key".to_vec(), decode(SERVICE_KEY)];
        let signature = decode(SIGNATURE);
        let signed = |player, expires_at, key: &[u8]| {
            session_key_is_signed(&keys, player, expires_at, key, &signature)
        };
        assert!(signed(PLAYER, EXPIRES_AT, b"player key"));
        assert!(!signed(Uuid::nil(), EXPIRES_AT, b"player key"));
        assert!(!signed(PLAYER, EXPIRES_AT + 1, b"player key"));
        assert!(!signed(PLAYER, EXPIRES_AT, b"another key"));
        assert!(!session_key_is_signed(
            &[],
            PLAYER,
            EXPIRES_AT,
            b"player key",
            &signature
        ));
    }
}
