//! `JigsawPlacement`: a start piece from the start pool, then children joined jigsaw to
//! jigsaw, highest placement priority first, until the depth or the space runs out.

mod alias;
mod attach;
mod child;
mod space;
mod start;

pub(crate) use start::start;

use std::rc::Rc;

use loam_world::structures::SavedPiece;

use super::geom::{BBox, Pos, Rotation};
use super::piece::{Site, StructurePiece};
use super::pool::Element;
use super::record;
use crate::worldgen::data::DataError;
use crate::worldgen::features::feature::Ctx;

/// `JigsawJunction`: where two pieces meet, which the beardifier smooths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Junction {
    /// X of the connected jigsaw.
    pub x: i32,
    /// The ground height at the join.
    pub ground_y: i32,
    /// Z of the connected jigsaw.
    pub z: i32,
    /// The height of the other piece's jigsaw over this one's.
    pub delta_y: i32,
    /// Whether the other piece is rigid.
    pub other_rigid: bool,
}

/// `PoolElementStructurePiece`.
#[derive(Clone, Debug)]
pub struct Piece {
    /// The element it places.
    pub element: Rc<Element>,
    /// The template origin.
    pub position: Pos,
    /// The rotation.
    pub rotation: Rotation,
    /// The box, grown by the expansion hack where it applies.
    pub bbox: BBox,
    /// The height of the ground above the box's floor.
    pub ground_level_delta: i32,
    /// The joins with other pieces.
    pub junctions: Vec<Junction>,
}

impl StructurePiece for Piece {
    fn bounding_box(&self) -> BBox {
        self.bbox
    }

    // ponytail: template placement is the next step of milestone 0.1.5.
    fn post_process(&self, _: &mut Ctx<'_>, _: &Site) -> Result<(), DataError> {
        Ok(())
    }

    fn as_jigsaw(&self) -> Option<&Piece> {
        Some(self)
    }

    fn save(&self) -> Option<SavedPiece> {
        Some(SavedPiece::Jigsaw(record::jigsaw(self)))
    }
}
