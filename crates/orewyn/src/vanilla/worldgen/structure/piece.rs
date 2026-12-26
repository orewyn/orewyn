//! What a piece of a structure is told when it is placed.

use super::geom::{BBox, Pos};

/// What a piece is told when it places its blocks about the chunk being decorated.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    /// The writable area. A piece writes nothing outside it.
    pub chunk_box: BBox,
    /// The centre of the start's first piece, at its lowest block.
    pub pivot: Pos,
}
