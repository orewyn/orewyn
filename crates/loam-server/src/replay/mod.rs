//! Recording an instance and replaying a recording with no network
//! ([ADR 0059](../../../docs/adr/0059-the-replay-boundary-at-the-kernels-input.md)).

mod record;
mod run;

pub use record::{config_digests, header, request};
pub use run::{Divergence, Outcome, ReplayRunError, run};
