//! The behaviours of the vanilla game that stay in the core: collision and player
//! movement, light, world rules, the engines of loot and advancements, and the
//! world data that a running world reads ([what the core is](../../../docs/design/core.md)).
//! `orewyn::vanilla` re-exports each module.
//!
//! Each module is one provider or engine and stands alone. A module may use
//! [`worldgen`] for the Java random sources and the block state registry, and
//! nothing here knows the protocol, the kernel or the plugin host.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod light;
pub mod loot;
pub mod physics;
pub mod progress;
pub mod reports;
pub mod rules;
pub mod worldgen;

// The modules name each other as they did inside `orewyn`.
use crate as vanilla;
use orewyn_model::{extraction, model};
