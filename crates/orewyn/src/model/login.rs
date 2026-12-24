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
    /// Send a login disconnect with this reason.
    Refuse(Text),
}
