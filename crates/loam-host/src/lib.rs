//! The Wasmtime plugin host: loads packages, links their imports to what
//! the manifest declares, isolates each plugin in its own store, and
//! limits its time and memory
//! ([ADR 0025](../../docs/adr/0025-wasmtime-version.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod bindings;
mod cache;
mod cell;
mod convert;
mod copy;
mod ctx;
mod discover;
mod engine;
mod error;
mod events;
mod factory;
mod host;
mod host_api;
mod linker;
mod load;
mod logs;
mod native;
mod placement;
mod plan;
mod prepare;
mod routed;
mod start;
mod val;

pub use error::BootError;
pub use events::PipelineSettings;
pub use host::{Host, LoadReport};
pub use native::{Idle, NativeContext, NativeFoundation};
pub use prepare::Headless;
