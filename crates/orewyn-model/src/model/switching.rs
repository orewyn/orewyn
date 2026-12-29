//! What a proxy asks its plugins before it moves a player to another instance.

use crate::model::profile::PlayerProfile;

/// A move that the new instance has accepted and that has not happened yet.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SwitchRequest {
    /// Who moves.
    pub profile: PlayerProfile,
    /// The name of the instance that they leave.
    pub from: String,
    /// The name of the instance that they go to.
    pub to: String,
}
