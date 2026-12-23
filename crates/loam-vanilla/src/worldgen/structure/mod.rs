//! Structures: where vanilla puts them and what jigsaw structures are made of
//! ([worlds](../../../../docs/design/worlds.md), milestone 0.1.5). Block placement is not
//! here: it needs the feature step.

mod beard;
#[cfg(test)]
mod beard_tests;
mod context;
mod data;
#[cfg(test)]
mod dimension_tests;
mod draw;
mod generate;
mod geom;
mod heights;
mod jigsaw;
mod json;
mod locate;
#[cfg(test)]
mod locate_tests;
mod mineshaft;
mod placement;
mod pool;
mod portal;
mod record;
mod rings;
#[cfg(test)]
mod search_tests;
mod tags;
mod template;
#[cfg(test)]
mod tests;
mod world;

pub use beard::{Beardifier, Rigid};
pub use data::{Adaptation, Catalog, StructureDef, StructureSet};
pub use geom::{BBox, Direction, Pos, Rotation};
pub use heights::Surface;
pub use jigsaw::{Junction, Piece};
pub use placement::{Grid, Placement, PlacementQuery, Reducer, Spread, potential_chunk};
pub use pool::{Element, ElementKind};
pub use record::chunk_structures;
pub use rings::{Rings, ring_positions};
pub use template::{Jigsaw, Template};
pub use world::{Start, WorldStructures};
