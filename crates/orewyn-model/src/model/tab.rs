//! The entries of the tab list, and what a plugin changes about one
//! ([ADR-0362](../../../../docs/adr/ADR-0362-plugins-control-the-tab-list.md)).

use uuid::Uuid;

use super::{GameMode, SignedSkin, Text};

/// A player of a game instance, as the player list of a proxy names them on its other
/// game instances ([ADR-0470](../../../../docs/adr/ADR-0470-one-player-list-for-a-proxy.md)).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ListedPlayer {
    /// The entry as everyone sees it.
    pub entry: TabListing,
    /// Their name.
    pub name: String,
    /// The profile properties, such as the skin textures.
    pub properties: Vec<SkinProperty>,
}

/// Whether a client can take `name` as the name of a player: 1 to 16 visible ASCII
/// characters, as vanilla checks a login.
#[must_use]
pub fn is_player_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 16 && name.chars().all(|c| c.is_ascii_graphic())
}

/// A profile property: its name, value and signature.
pub type SkinProperty = (String, String, Option<String>);

/// One entry as a client shows it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TabListing {
    /// Who.
    pub uuid: Uuid,
    /// Its game mode.
    pub mode: GameMode,
    /// The name shown in place of the player's own.
    pub name: Option<Text>,
    /// The name that the client takes as the player's, in place of the account name
    /// ([ADR-3541](../../../../docs/adr/ADR-3541-a-nickname-is-the-name-that-others-get.md)).
    pub nick: Option<String>,
    /// The skin that others see in place of the player's own
    /// ([ADR-3723](../../../../docs/adr/ADR-3723-plugins-change-the-skin-that-others-see.md)).
    #[serde(default)]
    pub skin: Option<SignedSkin>,
    /// The place in the list: higher comes first.
    pub order: i32,
    /// Whether the entry shows.
    pub listed: bool,
}

/// The fields of an entry that a plugin overrides; `None` leaves the field as it is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TabEntry {
    /// The name shown in the list in place of the player's own.
    pub name: Option<Text>,
    /// The place in the list: higher comes first. Vanilla's is 0.
    pub order: Option<i32>,
    /// Whether the entry shows at all.
    pub listed: Option<bool>,
}
