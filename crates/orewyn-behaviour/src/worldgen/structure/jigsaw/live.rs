//! What a jigsaw block grows.

use serde_json::Value;

use super::alias::Aliases;
use super::start::{Bounds, first, grow};
use super::{Ground, Piece};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::random::LegacyRandom;
use crate::vanilla::worldgen::structure::geom::Pos;

/// The greatest distance of a piece from the first one.
const REACH: i32 = 128;

/// The pieces from the pool `pool`, the first with its jigsaw named `target` at `at`, or
/// none when the pool has no such piece.
///
/// # Errors
/// When data that the pool reads is missing or malformed.
pub fn from_block(
    ground: &dyn Ground,
    (pool, target): (&str, &str),
    depth: i32,
    at: Pos,
    mut random: LegacyRandom,
) -> Result<Vec<Piece>, DataError> {
    let library = ground.library();
    let Some(first) = first(library, pool, Some(target), at, &mut random)? else {
        return Ok(Vec::new());
    };
    let [x, z] = [0, 2].map(|a| i32::midpoint(first.bbox.max[a], first.bbox.min[a]));
    let (bottom, center_y) = (first.origin[1], first.origin[1] + first.local[1]);
    let bounds = Bounds {
        depth,
        reach: (REACH, REACH),
        padding: (0, 0),
        expansion_hack: false,
    };
    let aliases = Aliases::new(&Value::Null, at, 0);
    let piece = first.at_height(bottom);
    grow(ground, &bounds, (piece, [x, center_y, z]), aliases, random)
}
