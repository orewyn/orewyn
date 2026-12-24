//! Accepting a token once.

use std::collections::BTreeSet;
use std::time::{Duration, SystemTime};

use super::{DOMAIN, TokenError, parse, unix_ms};
use crate::net::link::name::{InstanceName, Peer, Role};

/// How old a token may be and how much the clocks may differ.
#[derive(Debug, Clone, Copy)]
pub struct Window {
    /// Oldest accepted token.
    pub max_age: Duration,
    /// How far ahead of this clock the signer's clock may be.
    pub max_skew: Duration,
    /// Most tokens remembered at once. A full memory refuses new tokens.
    pub capacity: usize,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            max_age: Duration::from_secs(30),
            max_skew: Duration::from_secs(5),
            capacity: 100_000,
        }
    }
}

/// The replay memory of one instance. Keep one for the whole instance, not
/// one for each link: a replay on a second link must be refused too.
pub struct ReplayGuard {
    audience: InstanceName,
    window: Window,
    /// Tokens issued before this are refused: before the start, or so old
    /// that their memory is gone. It only rises, also if the clock steps back.
    floor_ms: u64,
    seen: BTreeSet<(u64, [u8; 16])>,
}

impl ReplayGuard {
    /// A guard for tokens addressed to `audience`, this instance. A restart
    /// loses the memory, so it refuses every token issued up to `now` plus
    /// [`Window::max_skew`]: an earlier guard may have accepted any of those.
    /// New tokens are refused for that long after the start.
    ///
    /// # Errors
    ///
    /// Fails if `now` is before 1970.
    pub fn new(
        audience: InstanceName,
        window: Window,
        now: SystemTime,
    ) -> Result<Self, TokenError> {
        let skew = u64::try_from(window.max_skew.as_millis()).unwrap_or(u64::MAX);
        Ok(Self {
            floor_ms: unix_ms(now)?.saturating_add(skew),
            audience,
            window,
            seen: BTreeSet::new(),
        })
    }

    /// Checks a token from the proxy `signer` and gives its payload. A token
    /// is good once.
    ///
    /// # Errors
    ///
    /// Says why the token is refused.
    pub fn verify<'t>(
        &mut self,
        signer: &Peer,
        token: &'t [u8],
        now: SystemTime,
    ) -> Result<&'t [u8], TokenError> {
        if signer.role != Role::Proxy {
            return Err(TokenError::NotAProxy);
        }
        let parsed = parse(token)?;
        let cert = webpki::EndEntityCert::try_from(&signer.certificate)
            .map_err(|_| TokenError::BadSignature)?;
        let message = [DOMAIN, parsed.body].concat();
        cert.verify_signature(webpki::aws_lc_rs::ED25519, &message, parsed.signature)
            .map_err(|_| TokenError::BadSignature)?;
        if parsed.audience != self.audience.as_str().as_bytes() {
            return Err(TokenError::WrongAudience);
        }
        let now_ms = unix_ms(now)?;
        let ms = |d: Duration| u64::try_from(d.as_millis()).unwrap_or(u64::MAX);
        let oldest = now_ms.saturating_sub(ms(self.window.max_age));
        self.floor_ms = self.floor_ms.max(oldest);
        if parsed.issued_ms < self.floor_ms {
            return Err(TokenError::Expired);
        }
        if parsed.issued_ms > now_ms.saturating_add(ms(self.window.max_skew)) {
            return Err(TokenError::NotYetValid);
        }
        while self.seen.first().is_some_and(|(at, _)| *at < self.floor_ms) {
            self.seen.pop_first();
        }
        let key = (parsed.issued_ms, parsed.nonce);
        if self.seen.contains(&key) {
            return Err(TokenError::Replayed);
        }
        if self.seen.len() >= self.window.capacity {
            return Err(TokenError::Busy);
        }
        self.seen.insert(key);
        Ok(parsed.payload)
    }
}
