//! World features: the 26.4.1 feature pipeline (`applyBiomeDecoration`), placement modifiers, block
//! predicates, state providers and the feature types the overworld uses.

#![allow(
    clippy::manual_midpoint,
    reason = "the float expressions are Java's, and midpoint can round differently"
)]

mod blockset;
mod column_scan;
mod decorate;
pub mod feature;
mod flat;
pub(crate) mod fossil_piece;
mod heightmap;
mod java_set;
pub(crate) mod jigsaw;
pub mod library;
mod modifier;
pub(crate) mod ocean;
mod placed;
pub(crate) mod plot;
pub mod pos;
mod positions;
mod predicate;
mod promote;
mod provider;
mod region;
mod registry;
mod state_provider;
mod survive;
mod tags;
mod template;
pub(crate) mod template_piece;
mod turn;
mod world;

pub use decorate::Decorator;
pub use heightmap::Heightmap;
pub use library::Library;
pub(crate) use placed::place_placed;
pub use predicate::{Dir, fluid_name};
pub use region::{ChunkChanges, ChunkData, PackedChunk, Region, Shared, StructureEntity};
pub use registry::{State, StateRegistry, flag};
pub use survive::{Level, can_survive};
pub use tags::Tags;
pub use world::alone::Decoration;
pub use world::{FeatureWorld, library_of};
