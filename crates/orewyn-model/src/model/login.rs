//! The login event: what the edge asks the kernel before it lets a player in.

use crate::model::profile::{ConnectionInfo, PlayerProfile};
use crate::model::text::Text;

/// What the edge raises after the session check and before login success.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LoginRequest {
    /// Who wants in. The session check has passed.
    pub profile: PlayerProfile,
    /// What the handshake said and where the client came from.
    pub connection: ConnectionInfo,
    /// The cookies that plugins asked for and the client has, by name. The
    /// client says what they hold, so nothing here is proof of anything.
    #[serde(default)]
    pub cookies: Vec<(String, Vec<u8>)>,
}

/// What the kernel answers.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LoginDecision {
    /// Let the player in.
    Allow,
    /// Let the player in, to the game instance of this name. Only a proxy
    /// acts on the name; a game instance lets the player in.
    Route(String),
    /// Send a login disconnect with this reason.
    Refuse(Text),
}

impl LoginDecision {
    /// Whether the player got in, whatever instance was named for them.
    #[must_use]
    pub const fn allows(&self) -> bool {
        !matches!(self, Self::Refuse(_))
    }
}
