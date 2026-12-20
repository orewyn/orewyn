//! The event pipeline: decide, resolve, apply, react.
//!
//! The merge code is pure and has no plugin runtime, so most tests need no
//! Wasmtime ([ADR 0043](../../../docs/adr/0043-the-merge-sort-key.md)).

pub mod decision;
pub mod merge;

pub use decision::{Entry, Origin, Outcome, Precedence, Ranked, Why};
