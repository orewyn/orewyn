//! Points of interest: vanilla's `poi/` files and the in-memory index.
//!
//! [`PoiChunk`] is the file form (`PoiManager`, `PoiSection`, `PoiRecord`).
//! [`PoiIndex`] holds chunks and answers queries by type, radius and distance,
//! and claims and releases tickets.

mod chunk;
mod index;
mod query;
#[cfg(test)]
mod tests;

pub use chunk::{PoiChunk, PoiRecord, PoiSection};
pub use index::PoiIndex;
pub use orewyn_shared::world::poi::{POI_TYPES, PoiType, poi_type};
pub use query::Occupancy;
