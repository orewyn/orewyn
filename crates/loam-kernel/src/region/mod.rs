//! Sections, regions and the region map of each world
//! ([ADR 0064](../../../docs/adr/0064-sections-and-footprints.md),
//! [ADR 0065](../../../docs/adr/0065-region-merge-split-and-keys.md)).
//!
//! The map is a pure function of the active sections and the tick: it never
//! reads a clock, a thread or the order in which positions arrived.

mod components;
mod footprint;
mod keys;
mod map;
mod merge;
mod split;

pub(crate) use footprint::corners;
pub use footprint::footprint;
pub use map::{Change, Region, Settings, WorldMap};
