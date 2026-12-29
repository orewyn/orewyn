//! The structure data of a chunk, as a generator hands it to storage: the starts in the chunk
//! and the chunks whose starts reach it.

use crate::world::prelude::{String, Vec};
use crate::world::{BlockPos, ChunkPos, Compound};

/// The answer of a structure search: the position, `None` when there is none in reach, or why
/// the search did not run.
pub type Located = Result<Option<BlockPos>, String>;

/// The bytes of a [`Located`] on its way from the host to a plugin. They are a tag (0 none, 1
/// found, 2 error), then three little-endian `i32` or the message.
#[must_use]
pub fn encode_located(answer: &Located) -> Vec<u8> {
    match answer {
        Ok(None) => [0].into(),
        Ok(Some(at)) => core::iter::once(1)
            .chain(<[i32; 3]>::from(*at).iter().flat_map(|v| v.to_le_bytes()))
            .collect(),
        Err(why) => core::iter::once(2).chain(why.bytes()).collect(),
    }
}

/// The answer that `bytes` hold. `None` is when they are not one.
#[must_use]
pub fn decode_located(bytes: &[u8]) -> Option<Located> {
    let (tag, rest) = bytes.split_first()?;
    match tag {
        0 if rest.is_empty() => Some(Ok(None)),
        1 => {
            let (words, tail) = rest.as_chunks::<4>();
            match (words, tail) {
                ([x, y, z], []) => Some(Ok(Some([*x, *y, *z].map(i32::from_le_bytes).into()))),
                _ => None,
            }
        }
        2 => core::str::from_utf8(rest).ok().map(|s| Err(s.into())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{BlockPos, decode_located, encode_located};

    #[test]
    fn a_located_answer_survives_its_bytes() {
        for answer in [
            Ok(None),
            Ok(Some(BlockPos::new(-30_000_000, 0, 7))),
            Err("no".into()),
        ] {
            assert_eq!(decode_located(&encode_located(&answer)), Some(answer));
        }
        for bad in [&[][..], &[0, 1], &[1, 2, 3], &[9]] {
            assert_eq!(decode_located(bad), None);
        }
    }
}

/// What vanilla keeps under a chunk's `structures` key.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChunkStructures {
    /// The starts in this chunk.
    pub starts: Vec<StructureStart>,
    /// By structure ID, the chunks whose start of it reaches this chunk.
    pub references: Vec<(String, Vec<ChunkPos>)>,
}

/// One start with its jigsaw pieces.
#[derive(Debug, Clone, PartialEq)]
pub struct StructureStart {
    /// The structure ID.
    pub id: String,
    /// The chunk it starts in.
    pub chunk: ChunkPos,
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
    pub position: BlockPos,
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
    pub source: BlockPos,
    /// The height of the other piece's jigsaw over this one's.
    pub delta_y: i32,
    /// Whether the other piece is rigid.
    pub rigid: bool,
}
