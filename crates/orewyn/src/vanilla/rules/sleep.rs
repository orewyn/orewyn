//! Sleeping: how many players must lie down, and what a skipped night changes.
//!
//! The count is a sum, so each region of a world counts its own players and one
//! task of the world adds them up and decides.

use crate::vanilla::rules::game_rules::{
    ADVANCE_TIME, ADVANCE_WEATHER, GameRules, PLAYERS_SLEEPING_PERCENTAGE,
};
use crate::vanilla::rules::weather::WeatherLevels;

/// Ticks a player lies in bed before the sleep counts towards the skip.
pub const DEEP_SLEEP_TICKS: u32 = 100;

/// The players of a world, or of one region of it, as sleeping sees them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sleepers {
    /// Players who are not spectators.
    pub active: u32,
    /// Those of them who are in bed.
    pub sleeping: u32,
    /// Players in bed for [`DEEP_SLEEP_TICKS`] or longer.
    pub deep: u32,
}

impl Sleepers {
    /// Counts one player; `slept` is the ticks in bed, or `None` if up.
    pub fn count(&mut self, spectator: bool, slept: Option<u32>) {
        let deep = slept.is_some_and(|t| t >= DEEP_SLEEP_TICKS);
        self.deep = self.deep.saturating_add(u32::from(deep));
        if !spectator {
            self.active = self.active.saturating_add(1);
            self.sleeping = self.sleeping.saturating_add(u32::from(slept.is_some()));
        }
    }

    /// Adds the players of another region.
    pub fn add(&mut self, other: Self) {
        self.active = self.active.saturating_add(other.active);
        self.sleeping = self.sleeping.saturating_add(other.sleeping);
        self.deep = self.deep.saturating_add(other.deep);
    }

    /// The sleepers it takes: `percentage` of the active players, rounded up, at least 1.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "vanilla computes this in a float; the casts saturate"
    )]
    pub fn needed(&self, percentage: i32) -> u32 {
        let product = i32::try_from(self.active)
            .unwrap_or(i32::MAX)
            .wrapping_mul(percentage);
        ((product as f32 / 100.0).ceil() as u32).max(1)
    }

    /// Whether the players are told about sleeping now that the count went from
    /// `before` to this: someone is or was in bed, and a number moved.
    #[must_use]
    pub fn announces(&self, before: Self, rules: &GameRules) -> bool {
        rules.int(PLAYERS_SLEEPING_PERCENTAGE) <= 100
            && (before.sleeping > 0 || self.sleeping > 0)
            && (before.active != self.active || before.sleeping != self.sleeping)
    }

    /// The night skip, if enough players have slept long enough.
    #[must_use]
    pub fn night_skip(&self, rules: &GameRules, levels: &WeatherLevels) -> Option<NightSkip> {
        let needed = self.needed(rules.int(PLAYERS_SLEEPING_PERCENTAGE));
        (self.sleeping >= needed && self.deep >= needed).then(|| NightSkip {
            wake_time: rules.bool(ADVANCE_TIME),
            clear_weather: rules.bool(ADVANCE_WEATHER) && levels.is_raining(),
        })
    }
}

/// What a skipped night does. Every sleeper also wakes up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NightSkip {
    /// Move the dimension's clock, if it has one, to the time of waking.
    pub wake_time: bool,
    /// End rain and thunder with [`crate::vanilla::rules::weather::Weather::reset`].
    pub clear_weather: bool,
}

#[cfg(test)]
mod tests;
