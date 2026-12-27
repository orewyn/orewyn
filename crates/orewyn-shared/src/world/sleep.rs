//! Sleeping: how many players must lie down, and what a skipped night changes.
//!
//! The count is a sum, so each region of a world counts its own players. One task of the world adds
//! them up and decides.

use crate::world::game_rules::{
    ADVANCE_TIME, ADVANCE_WEATHER, GameRules, PLAYERS_SLEEPING_PERCENTAGE,
};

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
    /// Counts one player. `slept` is the ticks in bed, or `None` if up.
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
    pub fn needed(&self, percentage: i32) -> u32 {
        let share = u64::from(self.active).saturating_mul(u64::from(percentage.unsigned_abs()));
        u32::try_from(share.div_ceil(100))
            .unwrap_or(u32::MAX)
            .max(1)
    }

    /// Whether the players are told about sleeping now that the count went from `before` to this.
    /// This is true when someone is or was in bed, and a number moved.
    #[must_use]
    pub fn announces(&self, before: Self, rules: &GameRules) -> bool {
        rules.int(PLAYERS_SLEEPING_PERCENTAGE) <= 100
            && (before.sleeping > 0 || self.sleeping > 0)
            && (before.active != self.active || before.sleeping != self.sleeping)
    }

    /// The night skip, if enough players have slept long enough.
    #[must_use]
    pub fn night_skip(&self, rules: &GameRules, raining: bool) -> Option<NightSkip> {
        let needed = self.needed(rules.int(PLAYERS_SLEEPING_PERCENTAGE));
        (self.sleeping >= needed && self.deep >= needed).then(|| NightSkip {
            wake_time: rules.bool(ADVANCE_TIME),
            clear_weather: rules.bool(ADVANCE_WEATHER) && raining,
        })
    }
}

/// What a skipped night does. Every sleeper also wakes up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NightSkip {
    /// Move the dimension's clock, if it has one, to the time of waking.
    pub wake_time: bool,
    /// End rain and thunder.
    pub clear_weather: bool,
}

#[cfg(test)]
mod tests;
