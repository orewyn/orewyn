//! What advancements give, and the ports to those who keep them
//! ([ADR-0285](../../../../docs/adr/ADR-0285-the-kernel-reports-deeds.md)).

pub use orewyn_shared::world::ListedAdvancement;

use super::{AdvancementFrame, AdvancementScreen, Deed, Doer};

/// What a completed advancement gives.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Earned {
    /// The advancement, `namespace:path`.
    pub id: String,
    /// The text component that tells everyone, if the advancement is announced.
    pub announcement: Option<Announcement>,
    /// Experience points.
    pub experience: u32,
    /// Recipes to unlock.
    pub recipes: Vec<String>,
    /// Loot tables to roll into the inventory.
    pub loot: Vec<String>,
    /// The function that plugins are told to run.
    pub function: Option<String>,
}

/// The chat message of a completed advancement.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Announcement {
    /// The frame, which picks the message.
    pub frame: AdvancementFrame,
    /// The title, as the JSON of a text component.
    pub title: serde_json::Value,
    /// The description, shown on hover.
    pub description: serde_json::Value,
}

/// How far a player is with one advancement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdvancementState {
    /// Whether it is completed.
    pub done: bool,
    /// The criteria by name, each with when it was obtained in milliseconds since the Unix
    /// epoch.
    pub criteria: Vec<(String, Option<i64>)>,
}

/// The advancements of one player as they stood at a publication of the view.
pub trait AdvancementReads: Send + Sync {
    /// As [`PlayerAdvancements::state`].
    fn state(&self, id: &str) -> Option<AdvancementState>;
}

/// The advancements of one player.
pub trait PlayerAdvancements: Send {
    /// Checks a deed against the criteria, and gives what it completed.
    fn happen(&mut self, doer: &Doer, deed: &Deed) -> Vec<Earned>;

    /// Obtains a criterion of the advancement `id`, or every one of them, and gives what
    /// that completed.
    ///
    /// # Errors
    ///
    /// No such advancement or criterion.
    fn grant(&mut self, id: &str, criterion: Option<&str>) -> Result<Vec<Earned>, String>;

    /// Takes a criterion away, or every one of them. True when the player had any of it.
    ///
    /// # Errors
    ///
    /// No such advancement or criterion.
    fn revoke(&mut self, id: &str, criterion: Option<&str>) -> Result<bool, String>;

    /// How far the player is with `id`; `None` when there is no such advancement.
    fn state(&self, id: &str) -> Option<AdvancementState>;

    /// What a view reads of them: the same value until the progress changes.
    fn frozen(&mut self) -> std::sync::Arc<dyn AdvancementReads>;

    /// The changes of the screen since the last call.
    fn screen(&mut self) -> Option<AdvancementScreen>;

    /// Keeps the progress.
    ///
    /// # Errors
    ///
    /// The data cannot be written.
    fn save(&self) -> Result<(), String>;
}

/// The advancements that plugins add to those of vanilla.
///
/// They are kept for each plugin, so adding one again changes nothing.
pub trait AdvancementBook: std::fmt::Debug + Send + Sync {
    /// Adds the advancement `id` of `plugin`, or replaces it, with `json` in the form
    /// of vanilla's data.
    ///
    /// # Errors
    ///
    /// The advancement is not one that can be shown and awarded.
    fn add(&self, plugin: &str, id: &str, json: &str) -> Result<(), String>;

    /// Drops every advancement of `plugin`.
    fn forget(&self, plugin: &str);

    /// Every advancement, those of vanilla too, in the order of their IDs.
    fn all(&self) -> Vec<ListedAdvancement>;
}

/// The advancements of an instance.
pub trait Advancements: AdvancementBook {
    /// The progress of a player who joins. `None` when it cannot be read.
    fn join(&self, player: uuid::Uuid) -> Option<Box<dyn PlayerAdvancements>>;

    /// As [`crate::model::PlayerStore::coming`].
    fn coming(&self, _player: uuid::Uuid) {}

    /// As [`crate::model::PlayerStore::not_coming`].
    fn not_coming(&self, _player: uuid::Uuid) {}

    /// As [`crate::model::PlayerStore::flush`].
    fn flush(&self) {}

    /// As [`crate::model::PlayerStore::retry`].
    fn retry(&self) {}

    /// As [`crate::model::PlayerStore::take_failures`].
    fn take_failures(&self) -> u64 {
        0
    }

    /// As [`crate::model::PlayerStore::unwritten`].
    fn unwritten(&self) -> Vec<uuid::Uuid> {
        Vec::new()
    }
}
