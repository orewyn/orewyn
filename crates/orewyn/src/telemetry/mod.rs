//! The names of everything that an instance tells about itself, in one
//! registry. The reference is generated from it and `cargo xtask check`
//! compares the code with it, so the three cannot drift
//! ([telemetry](../../../../docs/design/telemetry.md)).

pub mod attributes;
pub(crate) mod context;
mod instruments;
pub mod metrics;
pub mod spans;

pub use instruments::{HttpResult, Instruments, LoginTimer};
