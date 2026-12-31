//! Measures the ticks and tells plugins about the running instance. The time a
//! tick takes differs on every run, so the record keeps what plugins could read.

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use crate::kernel::tick::State;
use crate::kernel::{KernelParts, PluginSlot, Worlds};
use crate::model::operations::Operations;

pub(crate) mod operations;

/// Vanilla averages the tick time over this many ticks.
const WINDOW: usize = 100;

/// The times of the last ticks.
#[derive(Debug, Default)]
pub(crate) struct TickTimes {
    micros: VecDeque<u32>,
    /// The average that a replay takes from its record, instead of measuring.
    pub(crate) recorded: Option<u32>,
    /// What a replay takes from its record for backups, pregeneration and the profiler.
    pub(crate) operations: Option<Operations>,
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
        self.events.tick_began();
        self.apply_waiting_reload();
        let average = self.tick_times.average();
        let max_players = self.max_players();
        let set = self.ticking.set;
        let autosave = self.autosaves();
        let operations = self.published_operations();
        self.worlds.set_instance_facts(|facts| {
            facts.tick_micros = average;
            facts.max_players = max_players;
            facts.tick_rate = set.rate;
            facts.frozen = set.frozen;
            facts.step_ticks = set.step;
            facts.sprint_ticks = set.sprint;
            facts.autosave = autosave;
            facts.operations = operations;
        });
        self.note_tick_time(average);
    }

    /// Lists the plugins that are on, for `host:instance`.
    pub(crate) fn publish_running(&self) {
        publish(&self.slots, &self.worlds);
    }
}

impl KernelParts {
    /// The same list before the kernel runs, for a provider that is asked at load.
    pub fn publish_running(&self) {
        publish(&self.slots, &self.worlds);
    }
}

fn publish(slots: &[PluginSlot], worlds: &Worlds) {
    let loaded = slots.iter().map(|s| &s.manifest);
    let running: BTreeMap<String, String> = loaded
        .map(|m| (m.id.to_string(), m.version.to_string()))
        .collect();
    worlds.set_instance_facts(|facts| facts.set_plugins(&running));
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
