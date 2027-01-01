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
pub mod jigsaw;
pub mod library;
mod modifier;
mod placed;
pub mod plot;
pub mod pos;
mod positions;
mod predicate;
#[cfg(any(test, feature = "fuzz"))]
pub mod processor_fuzz;
mod promote;
mod provider;
mod region;
mod registry;
mod state_provider;
mod survive;
mod template;
mod turn;
mod world;

pub use library::Library;
pub use placed::place_placed;
pub use predicate::Dir;
pub use region::{ChunkData, Region, StructureEntity, shared_registry};
pub use registry::{State, StateRegistry, flag};
pub use survive::{Level, can_survive};
pub use orewyn_datapack::RegistryTags as Tags;
pub use world::library_of;
