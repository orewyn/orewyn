//! Key derivation and the two digests.

use hkdf::Hkdf;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use super::java_random::iv_pair;
use super::{Common, ExchangeError, PeerInfo, Side};
use crate::net::auth::base32;

/// Vanilla's fixed HKDF salt, after the session salt.
const SALT: [i64; 3] = [
    3_195_254_534_265_565_831,
    8_302_438_179_253_405_948,
    6_794_457_759_077_931_664,
];

/// The separator byte vanilla puts between digest inputs (`+`).
const SEP: u8 = 43;

/// The AES key and IV of one direction.
#[derive(Clone, PartialEq, Eq)]
pub struct DirectionKey {
    /// The AES-128 key.
    pub key: [u8; 16],
    /// The initial vector.
    pub iv: [u8; 16],
}

impl std::fmt::Debug for DirectionKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DirectionKey(..)")
    }
}

/// The keys of one login, derived from the shared secret.
pub struct Session {
    common: Common,
    a: PeerInfo,
    b: PeerInfo,
    a_to_b: [u8; 16],
    b_to_a: [u8; 16],
    auth: [u8; 32],
    integrity: [u8; 32],
}

impl Session {
    pub(super) fn derive(shared: &[u8], common: Common, a: PeerInfo, b: PeerInfo) -> Self {
        let mut salt = common.salt.to_be_bytes().to_vec();
        for part in SALT {
            salt.extend_from_slice(&part.to_be_bytes());
        }
        let hk = Hkdf::<Sha256>::new(Some(&salt), shared);
        let connection = format!("a={};b={};protocol={}", a.name, b.name, common.protocol);
        let auth_params = format!("a={};b={}", a.name, b.name);
        let expand = |label: &str, params: &str, out: &mut [u8]| {
            // The lengths are fixed and far below HKDF's limit, so this cannot fail.
            let _ = hk.expand(format!("{label};{params}").as_bytes(), out);
        };
        let (mut a_to_b, mut b_to_a, mut auth, mut integrity) =
            ([0; 16], [0; 16], [0; 32], [0; 32]);
        expand("a_to_b", &connection, &mut a_to_b);
        expand("b_to_a", &connection, &mut b_to_a);
        expand("authenticate", &auth_params, &mut auth);
        expand("verify", &auth_params, &mut integrity);
        Self {
            common,
            a,
            b,
            a_to_b,
            b_to_a,
            auth,
            integrity,
        }
    }

    fn integrity_mac(&self) -> Hmac<Sha256> {
        let mut mac =
            Hmac::<Sha256>::new_from_slice(&self.integrity).unwrap_or_else(|_| unreachable_key());
        mac.update(&self.common.protocol.to_be_bytes());
        mac.update(&[SEP]);
        mac.update(&self.common.salt.to_be_bytes());
        mac.update(&[SEP]);
        mac.update(&[if self.common.authenticate { 1 } else { 2 }]);
        for peer in [&self.a, &self.b] {
            mac.update(&[SEP]);
            mac.update(peer.name.as_bytes());
            mac.update(&[SEP]);
            mac.update(&peer.key);
        }
        mac
    }

    /// The integrity digest the client sends in its key packet.
    #[must_use]
    pub fn integrity_digest(&self) -> [u8; 32] {
        self.integrity_mac().finalize().into_bytes().into()
    }

    /// Checks the client's integrity digest in constant time.
    ///
    /// # Errors
    ///
    /// Fails if it does not match.
    pub fn verify_integrity(&self, digest: &[u8; 32]) -> Result<(), ExchangeError> {
        self.integrity_mac()
            .verify_slice(digest)
            .map_err(|_| ExchangeError::BadDigest)
    }

    /// The `serverId` both ends send to the session server.
    #[must_use]
    pub fn server_id(&self) -> String {
        let mut mac =
            Hmac::<Sha256>::new_from_slice(&self.auth).unwrap_or_else(|_| unreachable_key());
        mac.update(&self.a.key);
        mac.update(&[SEP]);
        mac.update(&self.b.key);
        let digest = mac.finalize().into_bytes();
        base32::encode_hex(digest.get(..25).unwrap_or_default())
    }

    /// The outbound and inbound keys of `side`.
    #[must_use]
    pub fn stream_keys(&self, side: Side) -> (DirectionKey, DirectionKey) {
        let (server_to_client, client_to_server) = iv_pair(&self.integrity_digest());
        let a_to_b = DirectionKey {
            key: self.a_to_b,
            iv: server_to_client,
        };
        let b_to_a = DirectionKey {
            key: self.b_to_a,
            iv: client_to_server,
        };
        match side {
            Side::Server => (a_to_b, b_to_a),
            Side::Client => (b_to_a, a_to_b),
        }
    }
}

#[allow(
    clippy::panic,
    reason = "HMAC accepts keys of any length, so this is unreachable"
)]
fn unreachable_key() -> Hmac<Sha256> {
    panic!("HMAC rejected a key")
}
