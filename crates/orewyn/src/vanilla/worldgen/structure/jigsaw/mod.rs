//! `JigsawPlacement`: a start piece from the start pool, then children joined jigsaw to
//! jigsaw, highest placement priority first, until the depth or the space runs out.

mod alias;
mod attach;
mod child;
mod live;
mod space;
mod start;

pub(crate) use live::from_block;
pub(crate) use start::start;

use std::rc::Rc;

use super::geom::{BBox, Pos, Rotation};
use super::heights::Surface;
use super::library::Library;
use super::pool::Element;

/// What assembly reads of the world that it grows in.
pub(crate) trait Ground {
    /// The pools and templates.
    fn library(&self) -> &Library;

    /// The lowest free height of a column.
    fn first_free(&self, x: i32, z: i32, surface: Surface) -> i32;

    /// The lowest and the highest block of the level.
    fn level(&self) -> (i32, i32);
}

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
