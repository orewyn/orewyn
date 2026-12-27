//! World formats other than Anvil, and what they share
//! ([ADR-0142](../../../docs/adr/ADR-0142-the-storage-crate-and-the-converter.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod anvil;
#[cfg(feature = "instance")]
pub mod backup;
mod convert;

pub use convert::{ConvertError, ConvertReport, Progress, convert};
pub use orewyn_polar::{Polar, VERSION as POLAR_VERSION};
pub use orewyn_schematic::{SchemError, schematic};
pub use orewyn_slime::Slime;
#[cfg(feature = "instance")]
pub(crate) use orewyn_storage::file;
pub use orewyn_storage::{
    WholeWorld, WorldFile, WorldImage, read_within, upgrade, write_atomic, zstd,
};
