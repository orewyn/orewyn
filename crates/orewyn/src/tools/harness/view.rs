//! What a test asserts on.

use crate::tools::harness::describe;
use crate::tools::harness::observe::{Observation, ObservationLog};
use crate::tools::harness::run::RunResult;

/// What a test asserts on: the observation log of the run.
pub struct View {
    pub(crate) log: ObservationLog,
    pub(crate) calls: std::collections::BTreeMap<String, u64>,
}

impl From<RunResult> for View {
    fn from(run: RunResult) -> Self {
        Self {
            log: run.log,
            calls: run.calls,
        }
    }
}

impl View {
    /// Everything that was observed.
    #[must_use]
    pub const fn log(&self) -> &ObservationLog {
        &self.log
    }

    /// How often the host called each plugin, by its ID. One call is what one phase of
    /// a tick hands to a plugin. A plugin that was never called is missing.
    #[must_use]
    pub const fn calls(&self) -> &std::collections::BTreeMap<String, u64> {
        &self.calls
    }

    /// The system messages that `player` saw, in order.
    #[must_use]
    pub fn messages(&self, player: &str) -> Vec<&str> {
        self.log.messages(player)
    }

    /// The blocks that `player` observed, as `x,y,z name[properties]`, in step order.
    #[must_use]
    pub fn blocks(&self, player: &str) -> Vec<&str> {
        self.log
            .of_kind("block")
            .into_iter()
            .filter(|o| o.subject == player)
            .map(|o| o.value.as_str())
            .collect()
    }

    /// The block entities that `player` observed, as `x,y,z type data`, `x,y,z none` or `unloaded`, in
    /// step order.
    #[must_use]
    pub fn block_entities(&self, player: &str) -> Vec<&str> {
        self.log
            .of_kind("block-entity")
            .into_iter()
            .filter(|o| o.subject == player)
            .map(|o| o.value.as_str())
            .collect()
    }

    /// The colours of the map `id` as `player` was sent them, row by row from north to
    /// south, 0 where nothing was sent. A `map-data` observation holds what each update
    /// brought.
    #[must_use]
    pub fn map_colors(&self, player: &str, id: i32) -> Vec<u8> {
        let mut picture = describe::map::blank();
        for seen in self.log.of_kind("map-data") {
            if seen.subject == player {
                describe::map::apply(&mut picture, id, &seen.value);
            }
        }
        picture
    }

    /// The server list looks, in order of the steps that asked.
    #[must_use]
    pub fn statuses(&self) -> Vec<&Observation> {
        self.log.of_kind("status")
    }
}
