//! orewyn: the instance, the libraries it is made of, and the developer tools.
//!
//! Each top-level module owns one concern, and some are crates of their own that
//! this one re-exports. `cargo xtask check` holds the direction of the
//! dependencies between them (docs/adr/ADR-0693-a-crate-for-each-concern.md).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod config;
#[cfg(all(feature = "instance", feature = "java"))]
pub mod edge;
pub mod extraction;
#[cfg(feature = "instance")]
pub(crate) mod flat;
#[cfg(feature = "instance")]
pub mod instance;
#[cfg(feature = "instance")]
pub mod kernel;
pub mod model;
#[cfg(feature = "net")]
pub mod net;
pub mod plugin;
#[cfg(feature = "java")]
pub mod protocol;
pub mod secret;
pub mod storage;
pub(crate) mod toml_error;
pub mod tools;
pub mod vanilla;
pub mod version;
pub mod wire;

pub use orewyn_telemetry as telemetry;
