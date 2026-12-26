//! The first-party vanilla providers: what makes an orewyn world behave like a
//! Java Edition world ([ADR-0312](../../../docs/adr/ADR-0312-four-crates.md)).
//!
//! Each module is one provider or engine and stands alone. A module may use
//! [`worldgen`] for the Java random sources and the block state registry, and
//! nothing here knows the protocol, the kernel or the plugin host.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod blocks;
pub mod light;
pub mod loot;
pub mod mobs;
pub mod physics;
pub mod progress;
pub mod redstone;
pub mod rules;
pub mod spawning;
pub mod worldgen;
