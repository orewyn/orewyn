//! Structures: where vanilla puts them and what jigsaw structures are made of
//! ([worlds](../../../../docs/design/worlds.md), milestone 0.1.5), and the interface through
//! which the feature step places their blocks ([`piece`]).

mod beard;
#[cfg(test)]
mod beard_tests;
mod buried_treasure;
pub mod coded;
mod context;
mod corner;
mod data;
#[cfg(test)]
mod dimension_tests;
mod draw;
mod end_city;
mod fortress;
mod generate;
mod geom;
mod heights;
mod jigsaw;
mod json;
mod library;
mod locate;
#[cfg(test)]
mod locate_tests;
mod mansion;
mod mineshaft;
mod monument;
mod ocean;
pub mod piece;
mod placement;
mod placing;
mod pool;
mod portal;
mod record;
mod rings;
mod scattered;
#[cfg(test)]
mod search_tests;
mod stronghold;
mod tags;
mod template;
mod templated;
#[cfg(test)]
mod tests;
mod turn;
mod world;

pub use beard::{Beardifier, Rigid};
pub use data::{Adaptation, Catalog, StructureDef, StructureSet};
pub(crate) use data::{biome_tag, registry_tag};
pub use geom::{BBox, Direction, Mirror, Pos, Rotation};
pub use heights::Surface;
pub(crate) use jigsaw::{Ground, from_block};
pub use jigsaw::{Junction, Piece};
pub use library::Library;
pub use piece::{AfterPlace, Site, StructurePiece};
pub(crate) use placement::large_feature_random;
pub use placement::{Grid, Placement, PlacementQuery, Reducer, Spread, potential_chunk};
pub use placing::{Placed, place_in_chunk};
pub use pool::{Element, ElementKind};
pub use record::chunk_structures;
pub(crate) use record::jigsaw as saved_jigsaw;
pub use rings::{Rings, ring_positions};
pub use template::{Jigsaw, Template};
pub use world::{Start, WorldStructures};
