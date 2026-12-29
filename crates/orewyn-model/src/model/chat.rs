//! Chat: what a player typed and what a reader gets
//! ([ADR-2622](../../../docs/adr/ADR-2622-signed-chat-is-relayed.md)). The
//! kernel carries a signature as bytes that it does not read.

mod command;

pub use command::{ChatKind, CommandLine, CommandMessage};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::{Span, Text};

/// A chat message of a player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Wire", into = "Wire")]
pub struct ChatMessage {
    /// What was typed. It is never read as markup.
    pub text: String,
    /// Names the message; nil for one from a link without signed chat.
    pub id: Uuid,
    /// The player's signature, if the message has one that was checked.
    pub signed: Option<Box<SignedChat>>,
}

impl ChatMessage {
    /// A message without ID and signature.
    #[must_use]
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            id: Uuid::nil(),
            signed: None,
        }
    }
}

/// The form of a [`ChatMessage`] on the link and in a replay: text alone as the
/// version before signed chat wrote it.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Wire {
    Text(String),
    Full {
        text: String,
        id: Uuid,
        #[serde(default)]
        signed: Option<Box<SignedChat>>,
    },
}

impl From<Wire> for ChatMessage {
    fn from(wire: Wire) -> Self {
        match wire {
            Wire::Text(text) => Self::plain(text),
            Wire::Full { text, id, signed } => Self { text, id, signed },
        }
    }
}

impl From<ChatMessage> for Wire {
    fn from(message: ChatMessage) -> Self {
        let ChatMessage { text, id, signed } = message;
        if id.is_nil() && signed.is_none() {
            Self::Text(text)
        } else {
            Self::Full { text, id, signed }
        }
    }
}

/// What a reader's client needs to verify a signed message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedChat {
    /// The chat session of the sender.
    pub session: Uuid,
    /// The place of the message in the sender's chain.
    pub index: i32,
    /// Milliseconds since the Unix epoch.
    pub timestamp: i64,
    /// The sender's salt.
    pub salt: i64,
    /// The signature, 256 bytes.
    pub signature: Vec<u8>,
    /// The signatures that the sender had last seen, 256 bytes each.
    pub last_seen: Vec<Vec<u8>>,
}

/// A line of chat on its way to one reader.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatLine {
    /// The whole line as text.
    pub line: Text,
    /// The player who wrote it, when the reader's client may hear it as
    /// theirs. `None` for a replaced text and for a line of another instance.
    pub by: Option<Box<ChatSender>>,
    /// Set for a message of a command: the client then shows it under that
    /// chat type, and `line` is what the log keeps.
    #[serde(default)]
    pub command: Option<Box<CommandMessage>>,
}

/// The author of a chat line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatSender {
    /// Who.
    pub player: Uuid,
    /// Their message, unchanged.
    pub message: ChatMessage,
    /// How the line shows around the message.
    pub form: ChatForm,
}

/// How a line shows around its message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatForm {
    /// `<name> message`, the chat type of vanilla.
    Vanilla {
        /// The sender's name.
        name: String,
    },
    /// A format of a plugin that holds the message once.
    Custom {
        /// What comes before the message.
        before: Text,
        /// What comes after it.
        after: Text,
        /// The style of the message: a span without text.
        style: Span,
    },
}
