//! Where the scoreboard is kept between two runs of the instance, and what a store reads.

use super::{Scoreboard, Slot};

/// The saved scoreboard of an instance.
pub trait ScoreboardStore: core::fmt::Debug + Send + Sync {
    /// The saved scoreboard, or `None` if there is none.
    ///
    /// # Errors
    ///
    /// It exists and cannot be read, or holds more than the scoreboard takes.
    fn load(&self) -> Result<Option<Scoreboard>, String>;

    /// Keeps the scoreboard.
    ///
    /// # Errors
    ///
    /// It cannot be written.
    fn save(&self, scoreboard: &Scoreboard) -> Result<(), String>;
}

impl Scoreboard {
    /// The slots that show an objective.
    pub fn slots(&self) -> impl Iterator<Item = (Slot, &str)> {
        self.slots.iter().map(|(&slot, name)| (slot, name.as_str()))
    }

    /// Whether it changed since the last call.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Says that what [`Self::take_changed`] took was not kept.
    pub fn keep_changed(&mut self) {
        self.changed = true;
    }
}
