//! The admin's rules: limits and actions, from the plugin's settings.

use super::motion::{MAX_FLYING, MAX_WALKING};

/// What the admin may tune. Each field names its setting key.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(clippy::struct_excessive_bools, reason = "one switch for each action")]
pub struct Rules {
    /// `max-walking`: blocks a tick for a player who may not fly.
    pub max_walking: f64,
    /// `max-flying`: blocks a tick for a player who may fly at the vanilla speed.
    pub max_flying: f64,
    /// `latency-cap-ms`: the most round trip that widens the limit; 0 turns
    /// the allowance off.
    pub latency_cap_ms: u32,
    /// `kick-after`: fly, pitch and speed flags before a kick; 0 never kicks.
    pub kick_after: u16,
    /// `forgive-ticks`: how often one flag of each check is forgiven, so rare
    /// flags from lag never add up to a kick; 0 never forgives.
    pub forgive_ticks: u64,
    /// `setback`: move a flagged player back.
    pub setback: bool,
    /// `aim`: run the aim check.
    pub aim: bool,
    /// `alert-player`: tell the flagged player.
    pub alert_player: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            max_walking: MAX_WALKING,
            max_flying: MAX_FLYING,
            latency_cap_ms: 1000,
            kick_after: 5,
            forgive_ticks: 1200,
            setback: true,
            aim: true,
            alert_player: true,
        }
    }
}
