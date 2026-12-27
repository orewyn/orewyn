//! The names of everything that an instance tells about itself, in one
//! registry. The reference is generated from it and `cargo xtask check`
//! compares the code with it, so the three cannot drift
//! ([telemetry](../../../docs/design/telemetry.md)).

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod attributes;
pub mod context;
mod instruments;
pub mod metrics;
pub mod spans;

pub use instruments::{HttpResult, Instruments, LoginTimer};
