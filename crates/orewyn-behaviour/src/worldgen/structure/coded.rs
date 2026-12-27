//! What the coded pieces share: the base of `StructurePiece` with its local coordinates and
//! block writers.

mod chest;

pub use chest::reorient;

use super::geom::Pos;
use crate::vanilla::worldgen::features::{State, flag};
