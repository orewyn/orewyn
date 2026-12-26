//! Velocity "modern" player information forwarding: the one place that
//! writes and checks its payload, so the sending and the accepting side
//! cannot differ ([ADR-0121](../../../docs/adr/ADR-0121-one-module-for-velocity-modern-forwarding.md)).
//!
//! The instance sends a login plugin request on [`CHANNEL`] with one byte,
//! the highest forwarding version it reads ([`request`]). The proxy answers
//! with [`write`], which [`read`] checks:
//!
//! | Field | Encoding |
//! |---|---|
//! | signature | 32 bytes, HMAC-SHA256 over everything after it, keyed with the shared secret |
//! | version | `VarInt`, 1 or 4 (both have the same fields) |
//! | address | string: the player's IP address, without a port |
//! | UUID | 16 bytes |
//! | name | string, at most 16 characters |
//! | properties | `VarInt` count, then name, value and an optional signature (a bool, then a string) |
//!
//! Versions 2 and 3 add a chat key that only clients before 1.19.3 have;
//! orewyn never asks for them. The payload has no nonce or timestamp: whoever
//! reads the link between proxy and instance can send it again.

use std::net::IpAddr;

use crate::protocol::generated::types::GameProfile;
use crate::protocol::{BoundedString, Decode, DecodeError, Encode, VarInt};
use hmac::{Hmac, KeyInit as _, Mac as _};
use sha2::Sha256;

pub use crate::net::auth::session::{Profile, ProfileProperty};

/// The channel of the login plugin request.
pub const CHANNEL: &str = "velocity:player_info";

/// The version with no chat key: what a sender picks for a request below [`LAZY_SESSION`].
const DEFAULT_VERSION: u8 = 1;
/// The newest version: the fields of version 1, and the client sends its chat session later.
const LAZY_SESSION: u8 = 4;
/// Bytes of an HMAC-SHA256.
const SIGNATURE_LEN: usize = 32;
/// The longest textual IP address, with room for an IPv6 zone.
const ADDRESS_MAX: usize = 64;

/// The secret that the proxy and the instance share. Its `Debug` form hides it.
#[derive(Clone)]
pub struct ForwardingSecret(Vec<u8>);

impl ForwardingSecret {
    /// The fewest bytes of a secret: what Velocity generates
    /// ([ADR-0482](../../../docs/adr/ADR-0482-a-forwarding-secret-has-at-least-12-bytes.md)).
    pub const MIN_LEN: usize = 12;

    /// The secret of these bytes; `None` if they are fewer than
    /// [`MIN_LEN`](Self::MIN_LEN), because a short key can be guessed from a
    /// signed answer.
    #[must_use]
    pub fn new(bytes: impl Into<Vec<u8>>) -> Option<Self> {
        let bytes = bytes.into();
        (bytes.len() >= Self::MIN_LEN).then_some(Self(bytes))
    }

    fn mac(&self) -> Option<Hmac<Sha256>> {
        // HMAC takes a key of any length, so this is always `Some`.
        Hmac::new_from_slice(&self.0).ok()
    }
}

impl std::fmt::Debug for ForwardingSecret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ForwardingSecret(..)")
    }
}

/// What a proxy says about a player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forwarded {
    /// The address the player connected from.
    pub address: IpAddr,
    /// The player, as the proxy checked them.
    pub profile: Profile,
}

impl Forwarded {
    /// The player of `profile`, who connected from `address`.
    #[must_use]
    pub const fn new(address: IpAddr, profile: Profile) -> Self {
        Self { address, profile }
    }
}

/// Why a forwarding payload is refused.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ForwardingError {
    /// Too short to hold a signature.
    #[error("{0} bytes are too few for a signature")]
    Short(usize),
    /// The signature does not fit: another secret, or a changed payload.
    #[error("wrong signature: the secrets differ or the payload was changed")]
    Signature,
    /// A version that orewyn does not read.
    #[error("forwarding version {0} is not supported")]
    Version(i32),
    /// The signed fields do not decode.
    #[error("bad payload: {0}")]
    Payload(#[from] DecodeError),
    /// The address is not an IP address.
    #[error("{0:?} is not an IP address")]
    Address(String),
    /// Bytes follow the last field.
    #[error("{0} bytes after the last field")]
    Trailing(usize),
}

/// The data of the instance's login plugin request.
#[must_use]
pub fn request() -> Vec<u8> {
    vec![LAZY_SESSION]
}

/// The answer of a proxy to a request with data `requested`. Name and
/// property values over the protocol's limits are cut.
#[must_use]
pub fn write(secret: &ForwardingSecret, player: &Forwarded, requested: &[u8]) -> Vec<u8> {
    let version = match requested {
        [v] if *v >= LAZY_SESSION => LAZY_SESSION,
        _ => DEFAULT_VERSION,
    };
    let mut body = Vec::with_capacity(128);
    VarInt(i32::from(version)).encode(&mut body);
    BoundedString::<ADDRESS_MAX>::truncated(&player.address.to_string()).encode(&mut body);
    crate::edge::states::login::wire_profile(&player.profile).encode(&mut body);
    sign(secret, &body)
}

/// `body` with its signature in front. Public for tests and the fuzz target,
/// which sign payloads that [`write`] would not produce.
#[must_use]
pub fn sign(secret: &ForwardingSecret, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(SIGNATURE_LEN + body.len());
    if let Some(mut mac) = secret.mac() {
        mac.update(body);
        out.extend_from_slice(&mac.finalize().into_bytes());
    }
    out.extend_from_slice(body);
    out
}

/// Checks the signature of a proxy's answer and reads it. Nothing after the
/// signature is looked at before the signature fits.
///
/// # Errors
///
/// Fails on a wrong signature, another version or a malformed field.
pub fn read(secret: &ForwardingSecret, answer: &[u8]) -> Result<Forwarded, ForwardingError> {
    let (signature, mut body) = answer
        .split_at_checked(SIGNATURE_LEN)
        .ok_or(ForwardingError::Short(answer.len()))?;
    let mut mac = secret.mac().ok_or(ForwardingError::Signature)?;
    mac.update(body);
    // Compares in constant time.
    mac.verify_slice(signature)
        .map_err(|_| ForwardingError::Signature)?;

    let version = VarInt::decode(&mut body)?.0;
    if ![DEFAULT_VERSION, LAZY_SESSION]
        .map(i32::from)
        .contains(&version)
    {
        return Err(ForwardingError::Version(version));
    }
    let address = BoundedString::<ADDRESS_MAX>::decode(&mut body)?;
    let profile = GameProfile::decode(&mut body)?;
    if !body.is_empty() {
        return Err(ForwardingError::Trailing(body.len()));
    }
    // Java writes the zone of a link-local IPv6 address after a `%`.
    let ip = address.as_str().split('%').next().unwrap_or_default();
    Ok(Forwarded {
        address: ip
            .parse()
            .map_err(|_| ForwardingError::Address(address.as_str().to_owned()))?,
        profile: Profile {
            id: profile.id,
            name: profile.name.into_string(),
            properties: profile
                .properties
                .iter()
                .map(|p| ProfileProperty {
                    name: p.name.as_str().to_owned(),
                    value: p.value.as_str().to_owned(),
                    signature: p.signature.as_ref().map(|s| s.as_str().to_owned()),
                })
                .collect(),
        },
    })
}

#[cfg(test)]
mod tests;
