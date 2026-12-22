//! What is kept of a player between visits, and where
//! ([ADR 0173](../../docs/adr/0173-player-data-in-the-vanilla-format.md)).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::client::GameMode;

/// A player as it was when it left.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct SavedPlayer {
    /// The world ID.
    pub dimension: String,
    /// `[x, y, z]`, finite.
    pub position: [f64; 3],
    /// `[yaw, pitch]`, finite.
    pub rotation: [f32; 2],
    /// The game mode.
    pub mode: GameMode,
    /// Whether the player flew.
    pub flying: bool,
}

// A store gives finite values only, so equality is total.
impl Eq for SavedPlayer {}

/// Where player data is kept.
pub trait PlayerStore: Send + Sync {
    /// The saved player, or `None` for one who is new.
    ///
    /// # Errors
    ///
    /// The data exists but cannot be read.
    fn load(&self, uuid: Uuid) -> Result<Option<SavedPlayer>, String>;

    /// Keeps a player.
    ///
    /// # Errors
    ///
    /// The data cannot be written.
    fn save(&self, uuid: Uuid, player: &SavedPlayer) -> Result<(), String>;
}
