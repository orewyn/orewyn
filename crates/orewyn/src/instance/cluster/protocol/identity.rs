//! Who a player is, as a proxy vouches for it to one game instance
//! ([ADR-0292](../../../../../../docs/adr/ADR-0292-signed-player-identity.md)).
//! A login carries it as a signed token ([`crate::net::link::token`]) and in no
//! other form, and only an accepted login may join.

use crate::clock::Clock;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use super::{decode, encode};
use crate::model::PlayerProfile;
use crate::net::link::token::{ReplayGuard, TokenError, TokenSigner, Window};
use crate::net::link::{InstanceName, Peer};

/// What a token says about a player: what the proxy checked and the game
/// instance cannot check itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerIdentity {
    /// Who, from the session check.
    pub profile: PlayerProfile,
    /// The address of the client, which IP bans go by.
    pub remote_ip: IpAddr,
}

/// Signs identities for one game instance. The proxy's side of a link.
#[derive(Clone)]
pub(crate) struct Voucher {
    signer: TokenSigner,
    game: InstanceName,
    clock: Arc<dyn Clock>,
}

impl Voucher {
    pub(crate) const fn new(
        signer: TokenSigner,
        game: InstanceName,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            signer,
            game,
            clock,
        }
    }

    /// A token that is good once, now, on this game instance.
    pub(crate) fn sign(&self, identity: &PlayerIdentity) -> Result<Vec<u8>, TokenError> {
        // A profile is far under the limit, so this is never `Malformed`.
        let payload = encode(identity).map_err(|_| TokenError::Malformed)?;
        self.signer.sign(&self.game, &payload, self.clock.wall())
    }
}

/// Accepts each token once. A game instance has one for all its links, so
/// that a token used on one link is refused on every other.
#[derive(Clone)]
pub(crate) struct Gate {
    guard: Arc<Mutex<ReplayGuard>>,
    clock: Arc<dyn Clock>,
}

impl Gate {
    pub(crate) fn new(audience: InstanceName, clock: Arc<dyn Clock>) -> Result<Self, TokenError> {
        let guard = ReplayGuard::new(audience, Window::default(), clock.wall())?;
        let guard = Arc::new(Mutex::new(guard));
        Ok(Self { guard, clock })
    }

    /// The identity in a token that `proxy` signed.
    pub(crate) fn open(&self, proxy: &Peer, token: &[u8]) -> Result<PlayerIdentity, TokenError> {
        let mut guard = self.guard.lock().unwrap_or_else(PoisonError::into_inner);
        let payload = guard.verify(proxy, token, self.clock.wall())?;
        decode(payload).map_err(|_| TokenError::Malformed)
    }
}
