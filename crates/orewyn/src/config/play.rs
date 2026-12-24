//! How the worlds treat their players: the vanilla settings that the
//! management protocol also changes.

use crate::config::ConfigError;
use crate::config::file::ConfigFile;
use crate::config::settings::value;
use crate::config::world_table::GAME_MODES;

/// The bounds of `entity-broadcast-range-percentage`, as vanilla.
pub(crate) const BROADCAST_RANGE: std::ops::RangeInclusive<u32> = 10..=1000;

/// The settings, as [`ConfigFile`] documents each.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    missing_docs,
    reason = "each field is documented on ConfigFile and in KEYS"
)]
pub struct PlayRules {
    pub pause_when_empty_seconds: u32,
    pub spawn_protection: u32,
    pub allow_flight: bool,
    pub gamemode: String,
    pub force_gamemode: bool,
    pub entity_broadcast_range_percentage: u32,
}

pub(crate) fn settings(f: &ConfigFile) -> Result<PlayRules, ConfigError> {
    if !GAME_MODES.contains(&f.gamemode.as_str()) {
        return Err(value(
            "gamemode",
            format!("the modes are {}", GAME_MODES.join(", ")),
        ));
    }
    if !BROADCAST_RANGE.contains(&f.entity_broadcast_range_percentage) {
        return Err(value(
            "entity-broadcast-range-percentage",
            "a percentage is 10 to 1000",
        ));
    }
    Ok(PlayRules {
        pause_when_empty_seconds: f.pause_when_empty_seconds,
        spawn_protection: f.spawn_protection,
        allow_flight: f.allow_flight,
        gamemode: f.gamemode.clone(),
        force_gamemode: f.force_gamemode,
        entity_broadcast_range_percentage: f.entity_broadcast_range_percentage,
    })
}
