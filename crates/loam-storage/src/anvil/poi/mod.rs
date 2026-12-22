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
mod types;

pub use chunk::{PoiChunk, PoiRecord, PoiSection};
pub use index::PoiIndex;
pub use query::Occupancy;
pub use types::{POI_TYPES, PoiType, poi_type};
