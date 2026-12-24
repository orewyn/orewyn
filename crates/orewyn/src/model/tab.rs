//! The entries of the tab list, and what a plugin changes about one
//! ([ADR i0515](../../../../docs/adr/i0515-plugins-control-the-tab-list.md)).

use uuid::Uuid;

use super::{GameMode, Text};

/// One entry as a client shows it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TabListing {
    /// Who.
    pub uuid: Uuid,
    /// Its game mode.
    pub mode: GameMode,
    /// The name shown in place of the player's own.
    pub name: Option<Text>,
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
