//! Structures: where vanilla puts them and what jigsaw structures are made of
//! ([worlds](../../../../docs/design/worlds.md), milestone 0.1.5). Block placement is not
//! here: it needs the feature step.

mod context;
mod data;
mod generate;
mod geom;
mod heights;
mod jigsaw;
mod json;
mod placement;
mod pool;
mod portal;
mod rings;
mod template;
#[cfg(test)]
mod tests;
mod world;

pub use data::{Adaptation, Catalog, StructureDef, StructureSet};
pub use geom::{BBox, Direction, Pos, Rotation};
pub use heights::Surface;
pub use jigsaw::{Junction, Piece};
pub use placement::{Grid, Placement, PlacementQuery, Reducer, Spread, potential_chunk};
pub use pool::{Element, ElementKind};
pub use rings::ring_positions;
pub use template::{Jigsaw, Template};
pub use world::{Start, WorldStructures};
