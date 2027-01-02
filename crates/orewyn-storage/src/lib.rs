//! What every world format uses: atomic files, zstd, JSON, whole-world files, the region
//! container trait and the upgrade of old data. It names no format
//! ([ADR-0693](../../../docs/adr/ADR-0693-a-crate-for-each-concern.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod file;
pub mod json;
pub mod region;
#[cfg(feature = "trace")]
pub use orewyn_model::files::trace;
pub mod upgrade;
mod whole;
pub use orewyn_model::wire::zstd;

pub use file::{read_within, write_atomic};
pub use whole::{WholeWorld, WorldFile, WorldImage};

use crate as storage;
use orewyn_model::{model, wire};
