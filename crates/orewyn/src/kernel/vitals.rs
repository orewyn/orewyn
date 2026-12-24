//! Measures the ticks and tells plugins about the running instance. The time a
//! tick takes differs on every run, so the record keeps what plugins could read.

use std::collections::{BTreeSet, VecDeque};
use std::time::Duration;

use crate::kernel::slot::PluginSlot;
use crate::kernel::tick::State;

/// Vanilla averages the tick time over this many ticks.
const WINDOW: usize = 100;

/// The times of the last ticks.
#[derive(Debug, Default)]
pub(crate) struct TickTimes {
    micros: VecDeque<u32>,
    /// The average that a replay takes from its record, instead of measuring.
    pub(crate) recorded: Option<u32>,
}

impl TickTimes {
    pub(crate) fn add(&mut self, took: Duration) {
        if self.micros.len() == WINDOW {
            self.micros.pop_front();
        }
        let micros = u32::try_from(took.as_micros()).unwrap_or(u32::MAX);
        self.micros.push_back(micros);
    }

    fn average(&self) -> u32 {
        if let Some(recorded) = self.recorded {
            return recorded;
        }
        let total: u64 = self.micros.iter().map(|&m| u64::from(m)).sum();
        let count = u64::try_from(self.micros.len()).unwrap_or(u64::MAX);
        u32::try_from(total.checked_div(count).unwrap_or(0)).unwrap_or(u32::MAX)
    }
}

impl State {
    /// Applies a waiting reload, then sets what plugins read in this tick and
    /// records the measured part.
    pub(crate) fn begin_tick(&mut self) {
        self.apply_waiting_reload();
        let average = self.tick_times.average();
        self.vitals.set_tick(average, self.max_players());
        self.note_tick_time(average);
    }

    /// Lists the plugins that are on, for `host:instance`.
    pub(crate) fn publish_running(&self) {
        let slots = self.slots.iter().filter(|s| s.on).map(PluginSlot::id);
        let worlds = self.world_plugins.iter().filter(|w| w.on);
        let ids: BTreeSet<String> = slots
            .chain(worlds.map(|w| &w.manifest.id))
            .map(ToString::to_string)
            .collect();
        self.vitals.set_plugins(Vec::from_iter(ids).join("\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tick_time_is_the_average_of_the_last_hundred_or_the_recorded_one() {
        let mut times = TickTimes::default();
        assert_eq!(times.average(), 0);
        times.add(Duration::from_millis(9));
        for _ in 0..WINDOW {
            times.add(Duration::from_millis(2));
        }
        assert_eq!(times.average(), 2000);
        times.recorded = Some(7);
        assert_eq!(times.average(), 7);
    }
}
