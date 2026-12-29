//! Signed chat of one connection: what its player signs and what its client
//! knows of the messages of others
//! ([ADR-2622](../../../../docs/adr/ADR-2622-signed-chat-is-relayed.md)).

mod inbound;
mod outbound;
mod wire;

use crate::net::auth::chat::{Chain, LastSeen, SignatureCache};
use crate::protocol::generated::types::ProfilePublicKey;

pub(crate) use inbound::Read;
pub(crate) use outbound::deliver;

/// The state of signed chat of one stay in play. A move to another instance
/// starts afresh, as the client does.
#[derive(Debug, Default)]
pub(crate) struct Relay {
    /// The chain of the player's chat session, once one is accepted.
    chain: Option<Chain>,
    /// The key of that session.
    key: Option<ProfilePublicKey>,
    /// The messages that the client has not acknowledged.
    seen: LastSeen,
    /// The signatures that the client holds.
    cache: SignatureCache,
    /// The signed chat messages sent to the client so far.
    sent: i32,
    /// The client shows no chat of players.
    pub(crate) muted: bool,
}
