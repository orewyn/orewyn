//! The event pipeline: decide, resolve, apply, react.
//!
//! The merge code is pure and has no plugin runtime, so most tests need no
//! Wasmtime ([ADR-0036](../../../../docs/adr/ADR-0036-the-merge-sort-key.md)).

mod act_call;
mod apply_call;
mod build_call;
pub mod catalog;
pub mod chain;
mod change_call;
mod command_call;
mod damage_call;
pub mod decision;
mod effect_call;
mod entity_act_call;
mod gateway_call;
pub mod ingest;
pub mod inspector;
mod item_call;
mod life_call;
mod lightning_call;
pub mod merge;
mod names;
mod portal_call;
pub mod resolve;
mod rest_call;
pub mod state;
mod target_call;
pub mod wire;

pub use catalog::Catalog;
pub use decision::{Entry, Origin, Outcome, Precedence, Ranked, Why};
pub(crate) use names::{WorldNames, world_name};
pub use names::{EventName, WorldName};
