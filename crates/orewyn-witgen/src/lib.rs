//! The contract generator of orewyn: it reads WIT and writes the Rust code
//! of contracts (traits, adapters, proxies) and the guest bindings of a plugin
//! that has its own WIT. The build script of `orewyn-contracts` runs it on the
//! platform's `wit/`, and `cargo orewyn build` runs it on a plugin's WIT
//! ([ADR-2599](../../../docs/adr/ADR-2599-generated-contract-code-is-built.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![allow(
    clippy::missing_errors_doc,
    clippy::must_use_candidate,
    reason = "a library of developer tools: its errors are anyhow errors with context"
)]

pub mod emit;
pub mod guest;
mod mark;
pub mod model;
pub mod plugin;
pub mod ty;
mod typed;
