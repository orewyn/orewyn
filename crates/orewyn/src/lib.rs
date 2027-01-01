//! Orewyn: the instance, the libraries it is made of, and the developer tools.
//!
//! Each top-level module owns one concern, and some are crates of their own that
//! this one re-exports. `cargo xtask check` holds the direction of the
//! dependencies between them (docs/adr/ADR-0693-a-crate-for-each-concern.md).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

#[cfg(feature = "instance")]
pub(crate) mod flat;
#[cfg(feature = "instance")]
pub mod instance;
pub mod plugin;
pub mod storage;
pub mod tools;
pub mod vanilla;

pub use orewyn_config as config;
#[cfg(all(feature = "instance", feature = "java"))]
pub use orewyn_edge as edge;
#[cfg(any(feature = "instance", feature = "xtask"))]
pub use orewyn_extract as extract;
#[cfg(feature = "instance")]
pub use orewyn_kernel as kernel;
pub use orewyn_model::{clock, extraction, model, secret, version, wire};
#[cfg(feature = "net")]
pub use orewyn_net as net;
#[cfg(feature = "java")]
pub use orewyn_protocol as protocol;
pub use orewyn_telemetry as telemetry;
