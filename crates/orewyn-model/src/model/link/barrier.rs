//! The barrier of a test harness: a pong that says a client's earlier packets are queued
//! ([ADR-0721](../../../../../docs/adr/ADR-0721-the-harness-runs-in-lockstep.md)).

use std::sync::atomic::Ordering;

use super::EdgeLink;

impl EdgeLink {
    /// A client sent [`SCRIPT_BARRIER`](crate::model::SCRIPT_BARRIER): what it sent before it
    /// is queued, for the packets of a connection are read in order.
    pub fn barrier(&self) {
        self.acts.barriers.fetch_add(1, Ordering::SeqCst);
    }

    /// How many barriers the edge has read.
    #[cfg(feature = "harness")]
    #[must_use]
    pub fn barriers_queued(&self) -> u64 {
        self.acts.barriers.load(Ordering::SeqCst)
    }
}
