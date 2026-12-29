//! Preview: this API can still change.
//!
//! The test harness for Orewyn plugins. It runs a real core with real plugins in one process, with
//! simulated players on the real protocol. It tests what a player or another plugin can observe. It
//! is not a mock of the host.
//!
//! A scenario holds inputs only: a seed, worlds, players and what they do, other
//! plugins, a number of steps, and when to reload. A run is deterministic in what
//! it records: an [`ObservationLog`] sorted by step.
//!
//! ```no_run
//! use orewyn::tools::harness::prelude::*;
//!
//! #[test]
//! fn the_motd_is_set() {
//!     Scenario::new()
//!         .plugin_under_test()
//!         .player("alice")
//!         .steps(6)
//!         .status_at(4)
//!         .assert(|view| {
//!             assert!(view.statuses()[0].value.contains("Ping"));
//!         });
//! }
//! ```
//!
//! The example is not run here: it needs the package that `cargo orewyn test` builds.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod act;
mod client;
mod clock;
mod compare;
mod config;
mod data;
mod describe;
#[cfg(test)]
mod determinism;
mod join;
mod live;
mod look;
mod observe;
mod package;
mod reports;
mod run;
mod scenario;
mod scenario_api;
mod scenario_arena;
mod scenario_packs;
mod scenario_people;
mod script;
mod sighting;
mod steps;
mod verdict;
mod view;
mod wait;

pub use crate::tools::testclient::protocol::generated::types::BlockFace as Face;
pub use observe::{Difference, Observation, ObservationLog};
pub use scenario::Action;
pub use scenario_api::Scenario;
pub use sighting::Sighting;
pub use view::View;

/// One import for a plugin's tests.
pub mod prelude {
    pub use crate::tools::harness::{Action, Face, ObservationLog, Scenario, Sighting, View};
}
