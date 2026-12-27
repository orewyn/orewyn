//! The time, weather and border that one player sees in place of the world's own
//! ([ADR-0366](../../../../docs/adr/ADR-0366-per-player-environment.md)).

/// What the weather looks like to a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Weather {
    /// No rain.
    Clear,
    /// Rain, or snow in cold biomes.
    Rain,
    /// Rain under a dark sky with lightning weather.
    Thunder,
}

/// A change of what one player sees; `None` shows the world's own again.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum EnvironmentChange {
    /// The time of day.
    Time(Option<PlayerTime>),
    /// The weather.
    Weather(Option<Weather>),
    /// The world border.
    Border(Option<PlayerBorder>),
}

/// The time of day of one player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlayerTime {
    /// The time of day, in ticks counted over all days.
    pub day: u64,
    /// Whether it goes on with the world's clock.
    pub moves: bool,
}

/// The border of one player: a square that only the client knows.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlayerBorder {
    /// The centre, as x and z.
    pub center: (f64, f64),
    /// The width in blocks.
    pub size: f64,
    /// The distance, in blocks, at which the client warns.
    pub warning_blocks: i32,
}
