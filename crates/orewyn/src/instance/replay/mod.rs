//! Recording an instance and replaying a recording with no network
//! ([ADR-0052](../../../docs/adr/ADR-0052-the-replay-boundary-at-the-kernels-input.md)).

pub(crate) mod detached;
pub(crate) mod record;
mod run;

pub use record::{config_digests, header, request};
pub use run::{Divergence, Outcome, ReplayRunError, run};
