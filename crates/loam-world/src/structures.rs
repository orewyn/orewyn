//! The structure data of a chunk, as a generator hands it to storage: the starts in the chunk
//! and the chunks whose starts reach it.

use crate::Compound;
use crate::prelude::{String, Vec};

/// What vanilla keeps under a chunk's `structures` key.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChunkStructures {
    /// The starts in this chunk.
    pub starts: Vec<StructureStart>,
    /// By structure ID, the chunks `(x, z)` whose start of it reaches this chunk.
    pub references: Vec<(String, Vec<(i32, i32)>)>,
}

/// One start with its jigsaw pieces.
#[derive(Debug, Clone, PartialEq)]
pub struct StructureStart {
    /// The structure ID.
    pub id: String,
    /// The chunk `(x, z)` it starts in.
    pub chunk: (i32, i32),
    /// The pieces.
    pub pieces: Vec<SavedPiece>,
}

/// One piece as vanilla saves it.
#[derive(Debug, Clone, PartialEq)]
pub enum SavedPiece {
    /// `minecraft:jigsaw`.
    Jigsaw(JigsawPiece),
    /// A piece that a structure lays out in code.
    Coded(CodedPiece),
}

/// A coded piece.
#[derive(Debug, Clone, PartialEq)]
pub struct CodedPiece {
    /// The piece type, such as `minecraft:shp`.
    pub id: &'static str,
    /// The lowest corner, then the highest.
    pub bounding_box: [i32; 6],
    /// `O`: the orientation as vanilla numbers horizontal directions, or -1.
    pub orientation: i32,
    /// `GD`: how deep in the layout the piece is.
    pub depth: i32,
    /// The keys of the piece type.
    pub data: Compound,
}

/// One jigsaw piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JigsawPiece {
    /// The lowest corner, then the highest.
    pub bounding_box: [i32; 6],
    /// The template origin.
    pub position: [i32; 3],
    /// `NONE`, `CLOCKWISE_90`, `CLOCKWISE_180` or `COUNTERCLOCKWISE_90`.
    pub rotation: &'static str,
    /// The height of the ground above the box's floor.
    pub ground_level_delta: i32,
    /// The joins with other pieces.
    pub junctions: Vec<PieceJunction>,
    /// The pool element as JSON text, in vanilla's field names.
    pub element: String,
}

/// Where two pieces meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PieceJunction {
    /// X, ground height and Z of the join.
    pub source: [i32; 3],
    /// The height of the other piece's jigsaw over this one's.
    pub delta_y: i32,
    /// Whether the other piece is rigid.
    pub rigid: bool,
}
