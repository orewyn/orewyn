//! The time of a world, as vanilla's clocks count it
//! ([ADR-0221](../../../docs/adr/ADR-0221-world-time-in-vanillas-files.md)).

use std::fmt::Debug;
use std::io;
use std::sync::Arc;

/// What a client is told about time.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TimeShown {
    /// The world's age and time of day, in ticks.
    World {
        /// Ticks that the world has run.
        game: u64,
        /// The time of day, counted over all days.
        day: u64,
        /// Ticks of day time for each tick, 0 when the clock is paused.
        rate: f32,
    },
    /// The ticks a second that the client runs at, and whether the game stands still.
    Ticking {
        /// Ticks a second.
        rate: f32,
        /// Whether entities and blocks stand still.
        frozen: bool,
    },
    /// The frozen ticks that the client runs now; 0 ends a step.
    Step(u32),
}

/// The clocks of one world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldTime {
    /// Ticks that the world has run.
    pub game: u64,
    /// The time of day over all days: 0 is sunrise, one day is 24000.
    pub day: u64,
    /// The part of a tick of day time that a slow or fast clock has collected.
    pub partial: f32,
    /// Ticks of day time for each tick of the world.
    pub rate: f32,
    /// Whether the time of day stands still.
    pub paused: bool,
}

impl Default for WorldTime {
    /// A new world: sunrise.
    fn default() -> Self {
        Self {
            game: 0,
            day: 0,
            partial: 0.0,
            rate: 1.0,
            paused: false,
        }
    }
}

impl WorldTime {
    /// Advances the clocks by one tick of the world.
    pub fn tick(&mut self) {
        self.game += 1;
        if !self.paused {
            self.partial += self.rate;
            let full = self.partial.floor();
            self.partial -= full;
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a whole number that is not negative"
            )]
            let full = full as u64;
            self.day = self.day.saturating_add(full);
        }
    }

    /// The rate that a client is to count at.
    #[must_use]
    pub const fn shown_rate(&self) -> f32 {
        if self.paused { 0.0 } else { self.rate }
    }
}

/// The files that keep one clock of a save.
pub trait SavedClock: Debug + Send + Sync {
    /// The saved time, or `None` for a save that has none.
    ///
    /// # Errors
    ///
    /// A file exists and cannot be read.
    fn read(&self) -> io::Result<Option<WorldTime>>;

    /// Keeps the time. A read-only save is left alone.
    ///
    /// # Errors
    ///
    /// A file cannot be read or written.
    fn write(&self, time: WorldTime) -> io::Result<()>;
}

/// The clock that a world runs on. Worlds of one save can share it.
#[derive(Debug, Clone)]
pub struct ClockSlot {
    /// The same for the worlds that share a clock.
    pub id: String,
    /// Where it is kept.
    pub saved: Arc<dyn SavedClock>,
}
