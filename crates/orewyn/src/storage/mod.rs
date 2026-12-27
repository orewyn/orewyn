//! World formats other than Anvil, and what they share
//! ([ADR-0142](../../../docs/adr/ADR-0142-the-storage-crate-and-the-converter.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod anvil;
#[cfg(feature = "instance")]
pub mod backup;
mod convert;
mod schem;
mod slime;

pub use convert::{ConvertError, ConvertReport, Progress, convert};
pub use orewyn_polar::{Polar, VERSION as POLAR_VERSION};
#[cfg(feature = "instance")]
pub(crate) use orewyn_storage::file;
pub use orewyn_storage::{
    WholeWorld, WorldFile, WorldImage, read_within, upgrade, write_atomic, zstd,
};
pub use schem::{SchemError, schematic};
pub use slime::Slime;
// The path that the formats here know the whole-world files by.
mod whole {
    #[cfg(test)]
    pub(super) use orewyn_storage::WholeWorld;
    pub(super) use orewyn_storage::{WorldFile, WorldImage};
}
