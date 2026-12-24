//! `addChildren` of each piece, in vanilla's order of random draws.

mod children;
mod factory;

use crate::vanilla::worldgen::math::java;
use std::rc::Rc;

use super::door::Door;
use super::piece::{Kind, Piece};
use super::weights::{Shape, Weight, weights};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};
use crate::vanilla::worldgen::structure::coded::Frame;
use crate::vanilla::worldgen::structure::geom::{BBox, Direction};
use crate::vanilla::worldgen::structure::heights::drop_below_sea;
use crate::vanilla::worldgen::structure::piece::StructurePiece;
use crate::vanilla::worldgen::structure::placement::large_feature_random;

/// The sea level of the overworld, and its lowest block.
const SEA_LEVEL: i32 = 63;
const MIN_Y: i32 = -64;

struct Builder {
    pieces: Vec<Piece>,
    /// The pieces whose children are still to be grown, as indices.
    pending: Vec<usize>,
    weights: Vec<Weight>,
    /// The room that must be next.
    imposed: Option<Shape>,
    /// The room drawn last, which is not drawn again at once.
    previous: Option<Shape>,
    random: LegacyRandom,
}

/// One attempt: the start stair and every room that grows from it.
fn attempt(random: LegacyRandom, (cx, cz): (i32, i32)) -> Builder {
    let mut builder = Builder {
        pieces: Vec::new(),
        pending: Vec::new(),
        weights: weights(),
        imposed: None,
        previous: None,
        random,
    };
    // `Direction.Plane.HORIZONTAL.getRandomDirection`.
    let facing = [
        Direction::North,
        Direction::East,
        Direction::South,
        Direction::West,
    ][java::index(builder.random.next_int_bounded(4))];
    let corner = [cx * 16 + 2, 64, cz * 16 + 2];
    let bbox = Frame::oriented_box(corner, facing, [5, 11, 5]);
    builder.pieces.push(Piece {
        frame: Frame::new(bbox, Some(facing), 0),
        kind: Kind::Start,
        door: Door::Opening,
    });
    builder.children(0);
    while !builder.pending.is_empty() {
        let bound = java::count(builder.pending.len());
        let at = java::index(builder.random.next_int_bounded(bound));
        let next = builder.pending.remove(at);
        builder.children(next);
    }
    builder
}

/// The pieces of the stronghold that starts in `chunk`, moved below the sea.
pub(in crate::vanilla::worldgen::structure) fn layout(
    seed: i64,
    (cx, cz): (i32, i32),
) -> Vec<Rc<dyn StructurePiece>> {
    let mut tries = 0;
    loop {
        let random = large_feature_random(seed.wrapping_add(tries), cx, cz);
        tries += 1;
        let mut builder = attempt(random, (cx, cz));
        let all = builder
            .pieces
            .iter()
            .map(|p| p.frame.bbox())
            .reduce(BBox::union);
        let Some(all) = all else { continue };
        let dy = drop_below_sea(&mut builder.random, all, (SEA_LEVEL, MIN_Y));
        if builder.pieces.iter().any(|p| p.kind == Kind::Portal) {
            return builder
                .pieces
                .into_iter()
                .map(|p| -> Rc<dyn StructurePiece> {
                    p.frame.move_by([0, dy, 0]);
                    Rc::new(p)
                })
                .collect();
        }
    }
}
