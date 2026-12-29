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
    /// Whether the client holds the registry data that `to` uses.
    pub same_registries: bool,
}

/// What the client sees of a move.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Transition {
    /// The loading screen.
    #[default]
    Screen,
    /// The client stays in play, unless that would leave it with data that
    /// does not fit.
    Seamless,
    /// The client stays in play whatever differs: the plugin answers for what
    /// the client makes of it.
    Unchecked,
}
