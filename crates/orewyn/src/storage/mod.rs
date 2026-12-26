//! World formats other than Anvil, and what they share
//! ([ADR-0142](../../../docs/adr/ADR-0142-the-storage-crate-and-the-converter.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod anvil;
#[cfg(feature = "instance")]
pub mod backup;
mod convert;
pub(crate) mod file;
mod json;
mod polar;
mod schem;
mod slime;
pub mod upgrade;
mod whole;
pub mod zstd;

pub use convert::{ConvertError, ConvertReport, Progress, convert};
pub use file::{read_within, write_atomic};
pub use polar::{Polar, VERSION as POLAR_VERSION};
pub use schem::{SchemError, schematic};
pub use slime::Slime;
pub use whole::{WholeWorld, WorldFile, WorldImage};
