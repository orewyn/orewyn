//! The structure data of one chunk in storage's neutral form.

use std::collections::BTreeMap;
use std::rc::Rc;

use loam_world::structures::{ChunkStructures, JigsawPiece, PieceJunction, StructureStart};

use super::data::Catalog;
use super::geom::Rotation;
use super::jigsaw::Piece;
use super::world::Start;

/// The starts of the chunk and the references of the starts that reach it.
///
/// Only jigsaw starts are recorded: the pieces of the other types are not ported, and
/// vanilla drops a start without pieces.
#[must_use]
pub fn chunk_structures(
    catalog: &Catalog,
    own: &[Rc<Start>],
    near: &[Rc<Start>],
) -> ChunkStructures {
    let id = |s: &Start| catalog.structures[s.structure].id.clone();
    let starts = own
        .iter()
        .filter(|s| !s.pieces.is_empty())
        .map(|s| StructureStart {
            id: id(s),
            chunk: s.chunk,
            pieces: s.pieces.iter().map(piece).collect(),
        })
        .collect();
    let mut references: BTreeMap<String, Vec<(i32, i32)>> = BTreeMap::new();
    for start in near.iter().filter(|s| !s.pieces.is_empty()) {
        references.entry(id(start)).or_default().push(start.chunk);
    }
    ChunkStructures {
        starts,
        references: references.into_iter().collect(),
    }
}

fn piece(p: &Piece) -> JigsawPiece {
    let ([x0, y0, z0], [x1, y1, z1]) = (p.bbox.min, p.bbox.max);
    JigsawPiece {
        bounding_box: [x0, y0, z0, x1, y1, z1],
        position: p.position,
        rotation: match p.rotation {
            Rotation::None => "NONE",
            Rotation::Clockwise90 => "CLOCKWISE_90",
            Rotation::Clockwise180 => "CLOCKWISE_180",
            Rotation::Counterclockwise90 => "COUNTERCLOCKWISE_90",
        },
        ground_level_delta: p.ground_level_delta,
        junctions: p
            .junctions
            .iter()
            .map(|j| PieceJunction {
                source: [j.x, j.ground_y, j.z],
                delta_y: j.delta_y,
                rigid: j.other_rigid,
            })
            .collect(),
        element: p.element.source.to_string(),
    }
}
