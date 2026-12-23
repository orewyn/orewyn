//! The login key exchange of Java Edition 26.4.
//!
//! The server is side A and the client side B. Vanilla's server calls
//! itself `server` and the client uses the player's name.

mod derive;
mod java_random;
pub mod spki;

use x25519_dalek::{PublicKey, StaticSecret};

pub use derive::{DirectionKey, Session};

/// The name the server uses for itself in the exchange, as vanilla.
pub const SERVER_NAME: &str = "server";

/// Why the exchange failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ExchangeError {
    /// The operating system gave no random bytes.
    #[error("no randomness: {0}")]
    Random(String),
    /// The peer's key is not an X25519 key in X.509 form.
    #[error("the peer's public key is not an X25519 key")]
    BadKey,
    /// The peer's key has a small order, so the shared secret is zero.
    #[error("the peer's public key gives no shared secret")]
    WeakKey,
    /// The client's integrity digest does not match ours.
    #[error("the integrity digest does not match")]
    BadDigest,
}

/// Values both sides agree on before the exchange.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Common {
    /// The protocol version.
    pub protocol: i32,
    /// The server's random salt.
    pub salt: i64,
    /// Whether the client joins with the session server.
    pub authenticate: bool,
}

/// Which end of the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Side A.
    Server,
    /// Side B.
    Client,
}

/// One end's name and public key, as used in the digests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerInfo {
    /// The name: `server`, or the player's name.
    pub name: String,
    /// The public key in X.509 form.
    pub key: Vec<u8>,
}

/// An X25519 key pair for one exchange.
pub struct KeyPair {
    secret: StaticSecret,
    public: [u8; 32],
}

impl KeyPair {
    /// Makes a key pair from the operating system's randomness.
    ///
    /// # Errors
    ///
    /// Fails if no random bytes are available.
    pub fn generate() -> Result<Self, ExchangeError> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|e| ExchangeError::Random(e.to_string()))?;
        Ok(Self::from_secret(bytes))
    }

    /// A key pair from fixed secret bytes, for test vectors. Use
    /// [`KeyPair::generate`] for real connections.
    #[must_use]
    pub fn from_secret(bytes: [u8; 32]) -> Self {
        let secret = StaticSecret::from(bytes);
        let public = PublicKey::from(&secret).to_bytes();
        Self { secret, public }
    }

    /// The public key in X.509 form, for the key packets.
    #[must_use]
    pub fn public_spki(&self) -> Vec<u8> {
        spki::encode(&self.public)
    }

    /// Runs the exchange with the peer's public key and derives the session.
    ///
    /// # Errors
    ///
    /// Fails if the peer's key is malformed or weak.
    pub fn agree(
        self,
        side: Side,
        own_name: &str,
        peer: &PeerInfo,
        common: Common,
    ) -> Result<Session, ExchangeError> {
        let peer_key = spki::decode(&peer.key).ok_or(ExchangeError::BadKey)?;
        let shared = self.secret.diffie_hellman(&PublicKey::from(peer_key));
        if !shared.was_contributory() {
            return Err(ExchangeError::WeakKey);
        }
        let own = PeerInfo {
            name: own_name.to_owned(),
            key: self.public_spki(),
        };
        let (a, b) = match side {
            Side::Server => (own, peer.clone()),
            Side::Client => (peer.clone(), own),
        };
        Ok(Session::derive(shared.as_bytes(), common, a, b))
    }
}

/// A random salt for [`Common::salt`].
///
/// # Errors
///
/// Fails if no random bytes are available.
pub fn random_salt() -> Result<i64, ExchangeError> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|e| ExchangeError::Random(e.to_string()))?;
    Ok(i64::from_be_bytes(bytes))
}
