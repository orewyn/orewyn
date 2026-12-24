//! The hour of a simulated world.

use super::Sim;

impl Sim {
    /// Sets the time of day, which dims the sky and moves the sun.
    pub fn set_day_time(&mut self, day_time: u64) {
        self.chunks.set_day_time(day_time);
    }
}
