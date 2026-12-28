//! The generated guest bindings that the SDK wraps and the test plugins use.
//!
//! The bindings of each world are generated from `wit/` when the crate is built. A plugin enables
//! the feature of its world. This is not an SDK: use `orewyn-sdk`
//! ([ADR-2599](../../../../docs/adr/ADR-2599-generated-contract-code-is-built.md)).
//!
//! The crate is `no_std`, so a plugin has no WASI imports at all: it
//! cannot open a file, a socket or a thread.

extern crate alloc;
#[doc(hidden)]
pub extern crate alloc as __alloc;

pub mod columns;
#[cfg(any(test, all(feature = "runtime", target_arch = "wasm32")))]
mod compare;
pub mod ping;
pub mod png;
#[cfg(all(feature = "runtime", target_arch = "wasm32"))]
mod runtime;
pub mod state;
mod worlds;

#[allow(unused_imports, reason = "empty when no world feature is enabled")]
pub use worlds::*;
