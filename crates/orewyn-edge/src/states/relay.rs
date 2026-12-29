//! Signed chat of one connection: what its player signs and what its client
//! knows of the messages of others
//! ([ADR-2622](../../../../docs/adr/ADR-2622-signed-chat-is-relayed.md)).

mod inbound;
mod outbound;
mod wire;

use std::collections::BTreeMap;

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::commands;
use crate::protocol::marker;

use crate::model::command::Node;
use crate::net::auth::chat::{Chain, LastSeen, SignatureCache};
use crate::protocol::Uuid;
use crate::protocol::generated::types::ProfilePublicKey;

pub(crate) use inbound::Read;
pub(crate) use outbound::deliver;

impl Relay {
    /// Sends the client its command tree, and keeps it: it is what the client
    /// parses a line with, so what it signs.
    pub(crate) async fn tree(
        &mut self,
        io: &mut Io<marker::Play>,
        roots: Vec<Node>,
    ) -> Result<(), EdgeError> {
        commands::tree(io, &roots).await?;
        self.tree = roots;
        Ok(())
    }
}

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
    /// The command tree that the client has.
    tree: Vec<Node>,
    /// The session and the place in it of the last message that the client
    /// got of each sender.
    shown: BTreeMap<Uuid, (Uuid, i32)>,
}
