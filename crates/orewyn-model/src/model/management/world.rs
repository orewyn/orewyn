//! A loaded world as the management protocol lists it.

use serde::Serialize;

use crate::model::Difficulty;

/// The weather that the players of a world see.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SeenWeather {
    /// No rain.
    Clear,
    /// It rains or snows.
    Rain,
    /// It thunders.
    Thunder,
}

/// The clock of a world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ClockReading {
    /// Ticks that the world has run.
    pub game: u64,
    /// The time of day over all days.
    pub day: u64,
}

/// One loaded world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldStatus {
    /// The world ID.
    pub id: String,
    /// The ID of its dimension type; `None` for a world without chunks.
    pub dimension: Option<String>,
    /// Players in it.
    pub players: usize,
    /// Chunks in memory.
    pub loaded_chunks: usize,
    /// Its clock.
    pub time: ClockReading,
    /// Its weather.
    pub weather: SeenWeather,
    /// Its difficulty.
    pub difficulty: Difficulty,
}
