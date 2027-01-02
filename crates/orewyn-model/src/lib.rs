//! The types that every other crate of an instance stands on: the neutral model
//! that the edge and the kernel share, the binary primitives and NBT, the game
//! version, the extraction stamp of the vanilla data, the writes that a crash cannot
//! cut short, and how secrets and broken TOML files are told.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod clock;
pub mod extraction;
pub mod files;
pub mod model;
pub mod secret;
pub mod toml_error;
pub mod version;
pub mod wire;

use orewyn_telemetry as telemetry;
