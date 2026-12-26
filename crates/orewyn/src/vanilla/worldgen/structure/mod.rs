//! Structures: where vanilla puts them and what jigsaw structures are made of
//! ([worlds](../../../../docs/design/worlds.md), milestone 0.1.5), and the interface through
//! which the feature step places their blocks ([`piece`]).

pub mod coded;
mod data;
mod geom;
mod jigsaw;
mod json;
mod library;
pub mod piece;
mod placement;
mod pool;
mod template;
mod turn;

pub use geom::{BBox, Direction, Mirror, Pos, Rotation};
pub use jigsaw::Piece;
pub(crate) use jigsaw::{Ground, from_block};
pub use library::Library;
pub use piece::Site;
pub(crate) use placement::large_feature_random;

pub use pool::{Element, ElementKind};
