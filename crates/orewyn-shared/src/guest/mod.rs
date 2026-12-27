//! The generated guest bindings that the SDK wraps and the test plugins use.
//!
//! `cargo xtask contracts` generates the bindings of each world into `generated/`. A plugin enables
//! the feature of its world. This is not an SDK: use `orewyn-sdk`
//! ([ADR-0026](../../docs/adr/ADR-0026-contract-generator-output.md)).
//!
//! The crate is `no_std`, so a plugin has no WASI imports at all: it
//! cannot open a file, a socket or a thread.

extern crate alloc;
#[doc(hidden)]
pub extern crate alloc as __alloc;

pub mod columns;
#[cfg(any(test, all(feature = "runtime", target_arch = "wasm32")))]
mod compare;
// Formatted by `cargo xtask contracts`; formatting it again takes half a minute.
#[rustfmt::skip]
mod generated;
pub mod ping;
pub mod png;
#[cfg(all(feature = "runtime", target_arch = "wasm32"))]
mod runtime;
pub mod state;

#[allow(unused_imports, reason = "empty when no world feature is enabled")]
pub use generated::*;
