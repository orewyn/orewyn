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
mod heightmap;
mod java_set;
pub mod library;
mod modifier;
mod placed;
mod predicate;
mod provider;
mod region;
mod registry;
mod state_provider;
mod survive;
mod tags;
mod template;
mod world;

pub use decorate::Decorator;
pub use heightmap::Heightmap;
pub use library::Library;
pub use region::{ChunkData, HEIGHT, MIN_Y, Region, Shared};
pub use registry::{State, StateRegistry, flag};
pub use tags::Tags;
pub use world::FeatureWorld;
