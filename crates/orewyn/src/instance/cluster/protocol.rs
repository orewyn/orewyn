//! The messages of the link between a proxy and a game instance: what
//! `model::link` carries between the edge and the kernel, as bytes
//! ([ADR-0291](../../../../../docs/adr/ADR-0291-messages-on-the-link.md)).
//!
//! A message is one `MessagePack` value with named fields, so a field added
//! with a default is read by the version before. A new kind of message is not:
//! it is sent only on a link whose version has it, and [`VERSION`] goes up.

mod card;
mod identity;
mod versions;
mod view;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::ClientAction;
use crate::model::ClientChange;
use crate::model::ConnectionInfo;
use crate::model::ListedPlayer;
use crate::model::LoginDecision;
use crate::model::PlayerCommand;
use crate::model::{StatusDecision, StatusRequest};
use crate::net::auth::session::ProfileProperty;

pub use card::PlayerCard;
pub use identity::PlayerIdentity;
pub(crate) use identity::{Gate, Voucher};
pub(crate) use versions::{
    ADDED_ENTRIES, CALLS, CHATTING, CLAIMS, COMMAND_CHAT, DRAINING, OPEN_CALLS, OTHER_PROXIES,
    PLAYER_LIST, PROXY_TREES, SHARING, SIGNED_CHAT, TAKEOVER, WHISPERS, WRITES, has_command,
};
pub use versions::{OLDEST, VERSION};
pub use view::{GameView, ViewedWorld};
pub(crate) use view::{ViewSource, added_entries};

/// The deepest nesting that a message is read to.
const MAX_DEPTH: usize = 64;

/// The most chunks in one message, so that a whole view does not pass the frame limit.
const CHUNKS_PER_MESSAGE: usize = 16;

/// What a proxy sends. A session is one stay of one player: the proxy numbers
/// them, so nothing late of an earlier stay reaches a new one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ToGame {
    /// A player entered play.
    Joined {
        /// Names the stay.
        session: u64,
        /// Who, as in the accepted [`Self::Login`] that this join uses up.
        uuid: Uuid,
        /// How they connected. The game instance sets the operator level
        /// itself and takes the address from the login's identity.
        connection: ConnectionInfo,
        /// The profile properties, such as the skin textures, which the
        /// players of other proxies are shown.
        #[serde(default)]
        properties: Vec<ProfileProperty>,
        /// The `traceparent` of the player's login, if the proxy exports it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        trace: Option<String>,
    },
    /// A player left.
    Left {
        /// Which stay.
        session: u64,
    },
    /// A player's client changed.
    Client {
        /// Which stay.
        session: u64,
        /// What changed.
        change: ClientChange,
    },
    /// A client did something.
    Acted {
        /// Which stay.
        session: u64,
        /// What.
        action: ClientAction,
    },
    /// A login waits for the plugins.
    Login {
        /// Names the answer.
        id: u64,
        /// Who wants in: a signed [`PlayerIdentity`].
        identity: Vec<u8>,
        /// As in [`Self::Joined`].
        connection: ConnectionInfo,
        /// The client's cookies, by name: no proof of anything.
        cookies: Vec<(String, Vec<u8>)>,
        /// The `traceparent` of the player's login, if the proxy exports it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        trace: Option<String>,
    },
    /// An accepted login ended before play.
    LoginAbandoned {
        /// Who.
        uuid: Uuid,
    },
    /// A status request waits for the plugins.
    Status {
        /// Names the answer.
        id: u64,
        /// The request.
        request: StatusRequest,
    },
}

/// What a game instance sends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ToProxy {
    /// Something for a player's client.
    Command {
        /// Which stay.
        session: u64,
        /// What.
        command: PlayerCommand,
    },
    /// The kernel let go of the player: nothing more comes for the stay.
    Closed {
        /// Which stay.
        session: u64,
    },
    /// The answer to a login.
    Login {
        /// Of which request.
        id: u64,
        /// Who, so that an answer that comes too late can be given back.
        uuid: Uuid,
        /// The answer.
        decision: LoginDecision,
    },
    /// The answer to a status request.
    Status {
        /// Of which request.
        id: u64,
        /// The answer.
        decision: StatusDecision,
    },
    /// The entries that the packs and plugins of the game instance add to one registry, in
    /// the order of their numbers. They come before the first [`Self::World`].
    Added {
        /// The registry, such as `minecraft:enchantment`.
        registry: String,
        /// Each entry's ID and its data as NBT bytes.
        entries: Vec<(String, Vec<u8>)>,
    },
    /// The cookies to ask a client for at login.
    Cookies(Vec<String>),
    /// The worlds and distances: first on a link, and again when they change.
    World(GameView),
    /// A player of another proxy, before the first command that shows them.
    Player(PlayerCard),
    /// A player of another proxy left the game instance.
    PlayerGone {
        /// Who.
        uuid: Uuid,
        /// Which of their stays, as in the [`PlayerCard`].
        stay: u64,
    },
    /// A player is on the game instance's player list, or their entry changed.
    Listed(ListedPlayer),
    /// A player is no longer on it.
    Unlisted {
        /// Who.
        uuid: Uuid,
    },
    /// The game instance stops: the proxy moves its players to another one and
    /// gives it no new ones ([ADR-0489](../../../../../docs/adr/ADR-0489-a-stopping-instance-drains.md)).
    Draining,
}

/// Bytes that are no message of this version.
#[derive(Debug, thiserror::Error)]
#[error("not a message: {0}")]
pub struct Malformed(String);

/// A message as bytes.
///
/// # Errors
///
/// A value that `MessagePack` cannot hold.
pub fn encode(message: &impl Serialize) -> Result<Vec<u8>, Malformed> {
    rmp_serde::to_vec_named(message).map_err(|e| Malformed(e.to_string()))
}

/// Reads a message from [`encode`] bytes.
///
/// # Errors
///
/// Fails on anything else, on bytes after the message and on deep nesting.
pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Malformed> {
    let mut rest = bytes;
    let mut reader = rmp_serde::Deserializer::new(&mut rest);
    reader.set_max_depth(MAX_DEPTH);
    let message = T::deserialize(&mut reader).map_err(|e| Malformed(e.to_string()))?;
    if rest.is_empty() {
        Ok(message)
    } else {
        Err(Malformed("bytes after the message".to_owned()))
    }
}

/// One command as the messages that carry it, in order.
pub(crate) fn command_messages(session: u64, command: PlayerCommand) -> Vec<ToProxy> {
    let wrap = |command| ToProxy::Command { session, command };
    match command {
        PlayerCommand::Chunks(chunks) if chunks.len() > CHUNKS_PER_MESSAGE => chunks
            .chunks(CHUNKS_PER_MESSAGE)
            .map(|part| wrap(PlayerCommand::Chunks(part.to_vec())))
            .collect(),
        other => vec![wrap(other)],
    }
}

#[cfg(test)]
mod tests;
