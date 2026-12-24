//! Points of interest: vanilla's `poi/` files.
//!
//! [`PoiChunk`] is the file form (`PoiManager`, `PoiSection`, `PoiRecord`). The index that
//! answers queries and takes claims is the kernel's (`WorldChunks::points_within`).

mod chunk;
mod points;
#[cfg(test)]
mod tests;

pub use chunk::{PoiChunk, PoiRecord, PoiSection};
pub use orewyn_shared::world::poi::{POI_TYPES, PoiType, poi_type};
