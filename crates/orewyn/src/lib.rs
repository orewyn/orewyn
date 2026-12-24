//! orewyn: the instance, the libraries it is made of, and the developer tools.
//!
//! Each top-level module owns one concern. `cargo xtask check` holds the
//! direction of the dependencies between them (docs/adr/i0313-four-crates.md).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod config;
#[cfg(feature = "instance")]
pub mod edge;
#[cfg(feature = "instance")]
pub mod instance;
#[cfg(feature = "instance")]
pub mod kernel;
pub mod model;
#[cfg(feature = "net")]
pub mod net;
pub mod plugin;
pub mod protocol;
pub mod storage;
pub mod tools;
pub mod vanilla;
