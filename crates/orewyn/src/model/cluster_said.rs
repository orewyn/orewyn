//! What the game instances of a cluster say to each other through the service
//! instance: chat and private messages.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::Text;

/// A private message to a player of another game instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Whisper {
    /// Who sent it, who hears whether it arrived.
    pub sender: Uuid,
    /// The sender's name.
    pub from: String,
    /// The name of the player it is for: as typed on the way out, as that
    /// player is called once the service instance found them.
    pub to: String,
    /// What it says.
    pub message: String,
}

/// One thing that goes from a game instance to others, or comes back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClusterSaid {
    /// A chat line.
    Chat(Text),
    /// A private message.
    Whisper(Whisper),
    /// Whether the service instance found the player of a private message.
    Whispered {
        /// The message.
        whisper: Whisper,
        /// Whether a game instance has the player.
        found: bool,
    },
}
