//! Signed tokens: a proxy vouches for a player identity to one instance. The
//! payload is opaque bytes. A token carries the time and a nonce, names its
//! audience and is signed with the Ed25519 key of the proxy's certificate, so
//! the receiver needs no other key than the one the link showed.
//!
//! Layout: format (1), issue time in Unix milliseconds (8), nonce (16),
//! audience length (1) and audience, payload length (2) and payload, then the
//! signature (64) over `orewyn-token-v1\0` and all bytes before it.

mod guard;

use std::time::{SystemTime, UNIX_EPOCH};

use aws_lc_rs::signature::Ed25519KeyPair;
use std::sync::Arc;

pub use guard::{ReplayGuard, Window};

use crate::net::link::error::LinkError;
use crate::net::link::name::InstanceName;

/// The longest payload.
pub const MAX_PAYLOAD: usize = 16 * 1024;

const FORMAT: u8 = 1;
const SIGNATURE: usize = 64;
/// Keeps a token signature apart from every other use of the key, such as TLS.
const DOMAIN: &[u8] = b"orewyn-token-v1\0";

/// Why a token was not made or not accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TokenError {
    /// The bytes are not a token.
    #[error("not a token")]
    Malformed,
    /// The payload is over [`MAX_PAYLOAD`].
    #[error("token payload too long")]
    TooLong,
    /// The signer is not a proxy instance.
    #[error("only a proxy instance may sign an identity")]
    NotAProxy,
    /// The signature does not fit: changed bytes or another key.
    #[error("bad token signature")]
    BadSignature,
    /// The token is for another instance.
    #[error("token for another instance")]
    WrongAudience,
    /// The token is older than the window, or from before this instance
    /// started.
    #[error("token too old")]
    Expired,
    /// The token is from too far in the future.
    #[error("token from the future: check the clocks")]
    NotYetValid,
    /// The token was used before.
    #[error("token already used")]
    Replayed,
    /// The replay memory is full.
    #[error("too many tokens in the window")]
    Busy,
    /// The clock or the random source failed.
    #[error("no time or randomness")]
    System,
}

/// The parts of a token, not yet checked in any way.
#[derive(Debug)]
pub struct Parsed<'a> {
    /// Issue time in Unix milliseconds.
    pub issued_ms: u64,
    /// The one-time value.
    pub nonce: [u8; 16],
    /// The instance name the token is for.
    pub audience: &'a [u8],
    /// The signed bytes.
    pub payload: &'a [u8],
    /// The signature.
    pub signature: &'a [u8],
    body: &'a [u8],
}

/// Splits a token into its parts. Trusts nothing: [`ReplayGuard::verify`]
/// does the checks.
///
/// # Errors
///
/// Fails on bytes that are not a whole token.
pub fn parse(token: &[u8]) -> Result<Parsed<'_>, TokenError> {
    let split = token.len().checked_sub(SIGNATURE);
    let (body, signature) = split
        .and_then(|at| token.split_at_checked(at))
        .ok_or(TokenError::Malformed)?;
    let mut rest = body;
    if take::<1>(&mut rest)? != [FORMAT] {
        return Err(TokenError::Malformed);
    }
    let issued_ms = u64::from_be_bytes(take(&mut rest)?);
    let nonce = take(&mut rest)?;
    let [len] = take(&mut rest)?;
    let audience = take_slice(&mut rest, usize::from(len))?;
    let len = usize::from(u16::from_be_bytes(take(&mut rest)?));
    if len > MAX_PAYLOAD {
        return Err(TokenError::TooLong);
    }
    let payload = take_slice(&mut rest, len)?;
    if !rest.is_empty() {
        return Err(TokenError::Malformed);
    }
    Ok(Parsed {
        issued_ms,
        nonce,
        audience,
        payload,
        signature,
        body,
    })
}

fn take<const N: usize>(rest: &mut &[u8]) -> Result<[u8; N], TokenError> {
    let (head, tail) = rest.split_first_chunk::<N>().ok_or(TokenError::Malformed)?;
    *rest = tail;
    Ok(*head)
}

fn take_slice<'a>(rest: &mut &'a [u8], len: usize) -> Result<&'a [u8], TokenError> {
    let (head, tail) = rest.split_at_checked(len).ok_or(TokenError::Malformed)?;
    *rest = tail;
    Ok(head)
}

fn unix_ms(time: SystemTime) -> Result<u64, TokenError> {
    let since = time.duration_since(UNIX_EPOCH).ok();
    since
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .ok_or(TokenError::System)
}

/// Signs tokens with an instance's key. See [`crate::net::link::Identity::signer`].
#[derive(Clone)]
pub struct TokenSigner(Arc<Ed25519KeyPair>);

impl TokenSigner {
    pub(crate) fn new(pkcs8: &[u8]) -> Result<Self, LinkError> {
        Ed25519KeyPair::from_pkcs8_maybe_unchecked(pkcs8)
            .map(|k| Self(Arc::new(k)))
            .map_err(|e| LinkError::Certificate(format!("private key is not Ed25519: {e}")))
    }

    /// A token for `audience` around `payload`, issued at `now`.
    ///
    /// # Errors
    ///
    /// Fails on a payload over [`MAX_PAYLOAD`] or without randomness.
    pub fn sign(
        &self,
        audience: &InstanceName,
        payload: &[u8],
        now: SystemTime,
    ) -> Result<Vec<u8>, TokenError> {
        let len = u16::try_from(payload.len())
            .ok()
            .filter(|_| payload.len() <= MAX_PAYLOAD)
            .ok_or(TokenError::TooLong)?;
        let audience = audience.as_str().as_bytes();
        let mut nonce = [0; 16];
        aws_lc_rs::rand::fill(&mut nonce).map_err(|_| TokenError::System)?;
        let mut signed = DOMAIN.to_vec();
        signed.push(FORMAT);
        signed.extend_from_slice(&unix_ms(now)?.to_be_bytes());
        signed.extend_from_slice(&nonce);
        signed.push(u8::try_from(audience.len()).map_err(|_| TokenError::TooLong)?);
        signed.extend_from_slice(audience);
        signed.extend_from_slice(&len.to_be_bytes());
        signed.extend_from_slice(payload);
        let signature = self.0.sign(&signed);
        let mut token = signed.split_off(DOMAIN.len());
        token.extend_from_slice(signature.as_ref());
        Ok(token)
    }
}
