//! What a test asserts on.

use crate::tools::harness::observe::{Observation, ObservationLog};

/// What a test asserts on: the observation log of the run at instance scope.
pub struct View {
    pub(crate) log: ObservationLog,
}

impl View {
    /// Everything that was observed.
    #[must_use]
    pub const fn log(&self) -> &ObservationLog {
        &self.log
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

    /// The server list looks, in order of the steps that asked.
    #[must_use]
    pub fn statuses(&self) -> Vec<&Observation> {
        self.log.of_kind("status")
    }
}
