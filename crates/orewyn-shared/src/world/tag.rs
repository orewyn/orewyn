//! The NBT value of plugins and contracts, [`orewyn_nbt::file::Tag`]. It is also the data that
//! a generator writes and that has no NBT codec of its own. An example is a block entity.
//! The extracted data keeps it as JSON in which each value names its type, such as
//! `{"long": 5}`, which `from_json` reads.

#[cfg(feature = "report")]
mod json;

#[cfg(feature = "report")]
pub use json::from_json;
pub use orewyn_nbt::file::{Compound, Tag};
