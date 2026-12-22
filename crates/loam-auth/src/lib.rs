//! Player authentication for Java Edition: the login key exchange and the
//! Mojang session check. No packet types live here.
//!
//! Since Java Edition 26.4 the login uses an X25519 key exchange instead
//! of RSA ([ADR 0018](../../docs/adr/0018-login-key-exchange.md)):
//!
//! 1. Both ends make an X25519 key pair and swap public keys.
//! 2. HKDF-SHA256 turns the shared secret into an AES key per direction,
//!    an HMAC key for the integrity digest, and one for the session digest.
//! 3. The client proves it saw the same exchange with the integrity digest.
//! 4. The session digest is the `serverId` of the session check.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::indexing_slicing, clippy::string_slice)]

mod base32;
pub mod exchange;
mod offline;
pub mod session;

pub use offline::offline_uuid;
