//! World features: the 26.4.1 feature pipeline, placement modifiers, block predicates, state
//! providers and the feature types the overworld uses.

#![allow(
    clippy::manual_midpoint,
    reason = "the float expressions are Java's, and midpoint can round differently"
)]

mod blockset;
mod column_scan;
pub mod feature;
mod heightmap;
mod java_set;
pub(crate) mod jigsaw;
pub mod library;
mod modifier;
mod placed;
pub(crate) mod plot;
pub mod pos;
mod positions;
mod predicate;
#[cfg(any(test, feature = "bench"))]
pub(crate) mod processor_fuzz;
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

pub use library::Library;
pub(crate) use placed::place_placed;
pub use predicate::Dir;
pub use region::{ChunkData, Region, StructureEntity};
pub use registry::{State, StateRegistry, flag};
pub use survive::{Level, can_survive};
pub use tags::Tags;
pub use world::library_of;
