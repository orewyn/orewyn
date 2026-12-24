//! The space still open to the pieces of a start.

use crate::vanilla::worldgen::structure::geom::BBox;

/// The space still open to pieces: a box less the boxes already in it. All edges are on
/// block boundaries, so vanilla's voxel shape test of a box deflated by a quarter block is
/// an overlap test of whole blocks.
pub(super) struct Free {
    outer: BBox,
    pub(super) taken: Vec<BBox>,
}

impl Free {
    pub(super) fn new(outer: BBox, taken: Vec<BBox>) -> Self {
        Self { outer, taken }
    }

    pub(super) fn fits(&self, b: &BBox) -> bool {
        self.outer.encloses(b) && !self.taken.iter().any(|t| t.intersects(b))
    }
}
