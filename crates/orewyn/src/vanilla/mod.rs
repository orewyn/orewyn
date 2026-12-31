//! The first-party vanilla providers: what makes an Orewyn world behave like a
//! Java Edition world ([ADR-0312](../../../docs/adr/ADR-0312-four-crates.md)).
//!
//! Each module is one provider or engine and stands alone. A module may use
//! [`worldgen`] for the Java random sources and the block state registry, and
//! nothing here knows the protocol, the kernel or the plugin host.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod blocks;
pub mod mobs;
pub mod redstone;
pub mod spawning;

pub use orewyn_behaviour::{light, loot, physics, progress, reports, rules, worldgen};
