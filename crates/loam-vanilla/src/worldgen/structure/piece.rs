//! The piece interface: what a structure start is made of, and how the decoration of a chunk
//! places it ([ADR 0330](../../../../../docs/adr/0330-one-piece-interface-for-all-structures.md)).

use std::fmt;
use std::rc::Rc;

use loam_world::structures::SavedPiece;

use super::geom::{BBox, Pos};
use super::jigsaw;
use crate::worldgen::data::DataError;
use crate::worldgen::features::ChunkData;
use crate::worldgen::features::feature::Ctx;

/// What `postProcess` is told about the chunk being decorated.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    /// The chunk being decorated.
    pub chunk: (i32, i32),
    /// The writable area: the chunk's columns, from one above the lowest block to the
    /// highest. A piece writes nothing outside it.
    pub chunk_box: BBox,
    /// `referencePos`: the centre of the start's first piece, at its lowest block.
    pub pivot: Pos,
}

/// `StructurePiece`.
///
/// A piece is placed once for each chunk that its box meets, on any worker and in any order.
/// It writes only inside [`Site::chunk_box`], and anything it keeps between calls must come
/// out the same whichever chunk asks first: derive it from the seed, the piece and the
/// terrain, not from what an earlier decoration left behind.
pub trait StructurePiece: fmt::Debug {
    /// The box, which may move while the piece is placed (`ScatteredFeaturePiece`).
    fn bounding_box(&self) -> BBox;

    /// Places the part of the piece that lies in the chunk. `ctx.random` is the decoration
    /// random source, seeded once for all starts of one structure in one chunk.
    ///
    /// # Errors
    /// When data that the piece reads is missing or malformed.
    fn post_process(&self, ctx: &mut Ctx<'_>, site: &Site) -> Result<(), DataError>;

    /// The jigsaw piece, which the beardifier treats differently from a coded one.
    fn as_jigsaw(&self) -> Option<&jigsaw::Piece> {
        None
    }

    /// Puts back what placing settled, such as the height of the piece, as `chunk` keeps it,
    /// before the piece is saved.
    fn restore(&self, _: Option<&ChunkData>) {}

    /// The piece as a chunk saves it, or `None` while its saved form is not ported; a start
    /// with such a piece is not saved.
    fn save(&self) -> Option<SavedPiece>;
}

/// `Structure.afterPlace`: what a structure does once its pieces are placed in a chunk, such
/// as the suspicious sand of a desert pyramid.
pub trait AfterPlace: fmt::Debug {
    /// Runs after the pieces of one start were placed in the chunk.
    ///
    /// # Errors
    /// When data that it reads is missing or malformed.
    fn after_place(
        &self,
        ctx: &mut Ctx<'_>,
        site: &Site,
        pieces: &[Rc<dyn StructurePiece>],
    ) -> Result<(), DataError>;
}

/// The box of a piece whose blocks are not ported: it shapes where the structure is, and
/// places and saves nothing.
// ponytail: only mineshafts use it. Upgrade path: their ported pieces replace it.
#[derive(Debug)]
pub struct Outline(pub BBox);

impl StructurePiece for Outline {
    fn bounding_box(&self) -> BBox {
        self.0
    }

    fn post_process(&self, _: &mut Ctx<'_>, _: &Site) -> Result<(), DataError> {
        Ok(())
    }

    fn save(&self) -> Option<SavedPiece> {
        None
    }
}
