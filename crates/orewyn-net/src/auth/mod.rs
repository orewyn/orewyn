//! Player authentication for Java Edition: the login key exchange, the
//! Mojang session check and signed chat. No packet types live here.
//!
//! Since Java Edition 26.4 the login uses an X25519 key exchange instead
//! of RSA ([ADR-0017](../../docs/adr/ADR-0017-login-key-exchange.md)):
//!
//! 1. Both ends make an X25519 key pair and swap public keys.
//! 2. HKDF-SHA256 turns the shared secret into an AES key per direction,
//!    an HMAC key for the integrity digest, and one for the session digest.
//! 3. The client proves it saw the same exchange with the integrity digest.
//! 4. The session digest is the `serverId` of the session check.
#![deny(clippy::indexing_slicing, clippy::string_slice)]

mod base32;
pub mod chat;
pub mod exchange;
mod offline;
pub mod session;

pub use offline::{name_uuid, offline_uuid};
