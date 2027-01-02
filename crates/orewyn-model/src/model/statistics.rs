//! A player's statistics: one counter store, and vanilla's `stats/<uuid>.json`
//! ([ADR-0286](../../../../docs/adr/ADR-0286-statistics-travel-with-the-player-data.md)).

use serde::{Deserialize, Serialize};

mod counters;
mod file;
mod ids;
mod store;

pub use file::BadStatistics;
pub use ids::{StatIds, StatKeys};
pub use store::Statistics;

/// What a statistic counts. The key of a counter is a block, item, entity type
/// or custom statistic, depending on the type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatType {
    /// Blocks mined.
    Mined,
    /// Items crafted.
    Crafted,
    /// Items used.
    Used,
    /// Items broken.
    Broken,
    /// Items picked up.
    PickedUp,
    /// Items dropped.
    Dropped,
    /// Mobs killed.
    Killed,
    /// Deaths by a mob.
    KilledBy,
    /// Vanilla's named counters, such as `minecraft:jump`.
    Custom,
}

impl StatType {
    /// Every type.
    pub const ALL: [Self; 9] = [
        Self::Mined,
        Self::Crafted,
        Self::Used,
        Self::Broken,
        Self::PickedUp,
        Self::Dropped,
        Self::Killed,
        Self::KilledBy,
        Self::Custom,
    ];

    /// The path of the type's identifier.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Mined => "mined",
            Self::Crafted => "crafted",
            Self::Used => "used",
            Self::Broken => "broken",
            Self::PickedUp => "picked_up",
            Self::Dropped => "dropped",
            Self::Killed => "killed",
            Self::KilledBy => "killed_by",
            Self::Custom => "custom",
        }
    }

    /// The registry that the keys of the type come from.
    #[must_use]
    pub fn key_registry(self) -> &'static str {
        match self {
            Self::Mined => "minecraft:block",
            Self::Crafted | Self::Used | Self::Broken | Self::PickedUp | Self::Dropped => {
                "minecraft:item"
            }
            Self::Killed | Self::KilledBy => "minecraft:entity_type",
            Self::Custom => "minecraft:custom_stat",
        }
    }
}

/// The counter and the value of one statistic.
pub type Stat = (StatType, String, i32);
