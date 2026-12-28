//! The one place where the kernel reads the wall clock. A tick's output must
//! not depend on it: it only paces the loop and measures time. A clippy
//! rule rejects `Instant::now` and `SystemTime::now` anywhere else in this
//! crate ([ADR-0052](../../../../docs/adr/ADR-0052-the-replay-boundary-at-the-kernels-input.md)).

use std::time::Instant;

/// The current time, for pacing and measuring only.
#[must_use]
#[allow(
    clippy::disallowed_methods,
    reason = "the one clock module; pacing and metrics never reach a tick's output"
)]
pub fn now() -> Instant {
    Instant::now()
}
