//! The signed chat of the client, as the vanilla 26.4.1 client keeps it: its
//! own chain, the messages it last saw, the signatures it holds and the
//! sessions of others. Every signed line that arrives is verified.

mod key;
mod receive;
pub(crate) mod render;
mod send;
mod tracker;

use std::collections::BTreeMap;

use crate::net::auth::chat::SignatureCache;
use crate::protocol::Uuid;

pub use key::PlayerKey;
pub(crate) use key::ServiceKey;
pub use send::Tamper;

/// How a line of chat reached the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatKind {
    /// A `player_chat` whose signature the client verified.
    Signed,
    /// A `player_chat` without a signature.
    Unsigned,
    /// A `disguised_chat`.
    Disguised,
    /// A `system_chat` in the chat.
    System,
    /// A `delete_chat` of a line that was verified: the line is that one.
    Deleted,
}

/// One line that the client was shown in its chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatReceived {
    /// How it came.
    pub kind: ChatKind,
    /// The line as markup.
    pub line: String,
    /// Who sent it, for a `player_chat`.
    pub sender: Option<Uuid>,
}

/// The chat session of another player.
#[derive(Debug)]
struct Session {
    id: Uuid,
    key: Vec<u8>,
    /// The place in the chain and the signature of the last message that was
    /// verified.
    last: Option<(i32, crate::net::auth::chat::Signature)>,
}

/// The signed chat of one connection.
#[derive(Default)]
pub(crate) struct ChatState {
    key: Option<PlayerKey>,
    /// The own session and the next place in its chain.
    own: Option<(Uuid, i32)>,
    tracker: tracker::Tracker,
    cache: SignatureCache,
    sessions: BTreeMap<Uuid, Session>,
    /// The `global_index` that the next `player_chat` must have.
    expected: i32,
    /// The IDs of the chat type registry.
    pub(crate) chat_types: Vec<String>,
    received: Vec<ChatReceived>,
    /// The verified lines by their signature, for `delete_chat`.
    lines: Vec<(crate::net::auth::chat::Signature, ChatReceived)>,
    /// The client sends no `chat_ack` of its own.
    silent: bool,
    salt: i64,
}
