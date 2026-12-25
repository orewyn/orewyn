//! The messages of the link between a proxy and a game instance: what
//! `model::link` carries between the edge and the kernel, as bytes
//! ([ADR i0265](../../../../../docs/adr/i0265-messages-on-the-link.md)).
//!
//! A message is one `MessagePack` value with named fields, so a field added
//! with a default is read by the version before. A new kind of message is not:
//! it is sent only on a link whose version has it, and [`VERSION`] goes up.

mod card;
mod identity;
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
use crate::net::link::Version;

pub use card::PlayerCard;
pub use identity::PlayerIdentity;
pub(crate) use identity::{Gate, Voucher};
pub(crate) use view::ViewSource;
pub use view::{GameView, ViewedWorld};

/// The version of the messages of this release.
pub const VERSION: Version = Version(14);

/// The first version of a service link that carries chat.
pub(crate) const CHATTING: Version = Version(13);

/// The first version of a service link that carries private messages.
pub(crate) const WHISPERS: Version = Version(14);

/// The first version with [`ToProxy::Listed`] and [`ToProxy::Unlisted`].
pub(crate) const PLAYER_LIST: Version = Version(11);

/// The first version of a service link that asks a holder to give a player up.
pub(crate) const TAKEOVER: Version = Version(12);

/// The first version of a service link that shares the operators and bans.
pub(crate) const SHARING: Version = Version(10);

/// The first version of a service link with claims and releases.
pub(crate) const CLAIMS: Version = Version(9);

/// The first version of a service link that takes writes.
pub(crate) const WRITES: Version = Version(8);

/// The first version with [`ToProxy::Player`] and [`ToProxy::PlayerGone`].
pub(crate) const OTHER_PROXIES: Version = Version(4);

/// The first version with [`PlayerCommand::SystemMessage`].
const SYSTEM_MESSAGES: Version = Version(2);

/// The first version with [`PlayerCommand::Vanished`].
const VANISHED: Version = Version(3);

/// The first version with [`PlayerCommand::Outline`].
const OUTLINES: Version = Version(5);

/// The first version with [`Click::Plugin`](crate::model::Click::Plugin) in a message.
const MESSAGE_CLICKS: Version = Version(6);

/// The first version with [`Menu::screen`](crate::model::Menu::screen).
const MENU_SCREENS: Version = Version(7);

/// Whether a proxy on a link of `version` can read `command`.
pub(crate) fn has_command(version: Version, command: &PlayerCommand) -> bool {
    let since = match command {
        PlayerCommand::SystemMessage { .. } => SYSTEM_MESSAGES,
        PlayerCommand::Vanished(_) => VANISHED,
        PlayerCommand::Outline(..) => OUTLINES,
        PlayerCommand::OpenMenu(menu) if menu.screen.is_some() => MENU_SCREENS,
        PlayerCommand::Message(text) if text.has_plugin_click() => MESSAGE_CLICKS,
        _ => return true,
    };
    version >= since
}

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
