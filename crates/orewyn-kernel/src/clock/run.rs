//! A day that a plugin runs
//! ([ADR-3764](../../../../docs/adr/ADR-3764-a-plugin-runs-the-day-at-the-rate-of-the-clock.md)).

use crate::kernel::tick::State;

impl State {
    /// Runs the day of a world for this tick, at the rate of its clock. A paused clock
    /// stands. It is no jump: players hear it within a second, and no event is raised.
    pub(crate) fn run_day(&mut self, world: &str) {
        let id = self.clock_id(world);
        let time = self.time_of(world);
        // Once a tick, however many of the worlds that share the clock ask.
        if time.paused || self.clocks.ran.insert(id, self.tick) == Some(self.tick) {
            return;
        }
        let time = self.time_of(world);
        time.partial += time.rate;
        let before = time.day;
        // At most a rate's ticks, which is 1000.
        while time.partial >= 1.0 {
            time.partial -= 1.0;
            time.day = time.day.saturating_add(1);
        }
        if time.day != before {
            self.dim_skies(world);
        }
    }

    /// The ticks of day time that a client counts by itself for each tick: the rate of the
    /// clock while a plugin runs the day, else 0.
    pub(super) fn client_rate(&mut self, world: &str) -> f32 {
        let id = self.clock_id(world);
        // Asked in the last tick, as settings apply at the end of one.
        let runs = self.clocks.ran.get(&id).is_some_and(|t| t + 1 >= self.tick);
        let time = self.time_of(world);
        if runs && !time.paused { time.rate } else { 0.0 }
    }
}
