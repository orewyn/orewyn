//! How a fortress grows from its start crossing: pieces drawn by weight and joined at the
//! open ends of earlier ones.

use crate::vanilla::worldgen::math::java;
use std::rc::Rc;

use super::super::coded::Frame;
use super::super::geom::{BBox, Direction};
use super::super::piece::StructurePiece;
use super::foot::{Foot, Side, foot, orient_box};
use super::weights::{BRIDGE, CASTLE, Weight};
use super::{Kind, Piece};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// `Direction.Plane.HORIZONTAL`.
const HORIZONTAL: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];

struct Builder {
    random: LegacyRandom,
    pieces: Vec<Piece>,
    pending: Vec<usize>,
    bridge: Vec<Weight>,
    castle: Vec<Weight>,
    previous: Option<Kind>,
}

impl Builder {
    /// `createPiece`: the piece at `foot`, if it is high enough and meets no other.
    fn create(&mut self, kind: Kind, foot: &Foot, depth: i32) -> Option<Piece> {
        let (offset, size) = kind.shape();
        let bbox = orient_box(foot, offset, size);
        let free =
            bbox.min[1] > 10 && !self.pieces.iter().any(|p| p.frame.bbox().intersects(&bbox));
        if !free {
            return None;
        }
        let kind = match kind {
            Kind::RightTurn { .. } => Kind::RightTurn {
                chest: self.random.next_int_bounded(3) == 0,
            },
            Kind::LeftTurn { .. } => Kind::LeftTurn {
                chest: self.random.next_int_bounded(3) == 0,
            },
            Kind::EndFiller { .. } => Kind::EndFiller {
                seed: self.random.next_int(),
            },
            other => other,
        };
        let frame = Frame::new(bbox, Some(foot.facing), depth);
        Some(Piece { kind, frame })
    }

    /// `generatePiece`: five draws by weight, then a broken end.
    fn draw_piece(&mut self, castle: bool, foot: &Foot, depth: i32) -> Option<Piece> {
        let list = if castle { &self.castle } else { &self.bridge };
        let limited = list.iter().any(|w| w.max > 0 && w.placed < w.max);
        let total: i32 = list.iter().map(|w| w.chance).sum();
        if limited && total > 0 && depth <= 30 {
            for _ in 0..5 {
                if let Some(piece) = self.try_draw(castle, total, foot, depth) {
                    return Some(piece);
                }
            }
        }
        self.create(Kind::EndFiller { seed: 0 }, foot, depth)
    }

    // complexity: 23, from before the limit (#1446)
    fn try_draw(&mut self, castle: bool, total: i32, foot: &Foot, depth: i32) -> Option<Piece> {
        let mut pick = self.random.next_int_bounded(total);
        let count = if castle {
            self.castle.len()
        } else {
            self.bridge.len()
        };
        for i in 0..count {
            let w = if castle {
                self.castle[i]
            } else {
                self.bridge[i]
            };
            pick -= w.chance;
            if pick >= 0 {
                continue;
            }
            let full = w.max != 0 && w.placed >= w.max;
            if full || self.previous == Some(w.kind) && !w.in_row {
                return None;
            }
            if let Some(piece) = self.create(w.kind, foot, depth) {
                self.previous = Some(w.kind);
                let list = if castle {
                    &mut self.castle
                } else {
                    &mut self.bridge
                };
                list[i].placed += 1;
                if list[i].max != 0 && list[i].placed >= list[i].max {
                    list.remove(i);
                }
                return Some(piece);
            }
        }
        None
    }

    /// `generateAndAddPiece`.
    fn child(&mut self, parent: usize, side: Side, castle: bool) {
        let start = self.pieces[0].frame.bbox();
        let from = &self.pieces[parent].frame;
        let Some(facing) = from.orientation else {
            return;
        };
        let foot = foot(from.bbox(), facing, side);
        let depth = from.depth;
        let near =
            (foot.at[0] - start.min[0]).abs() <= 112 && (foot.at[2] - start.min[2]).abs() <= 112;
        if !near {
            // Vanilla makes the broken end and leaves it out, but its seed is drawn.
            let _ = self.create(Kind::EndFiller { seed: 0 }, &foot, depth);
            return;
        }
        if let Some(piece) = self.draw_piece(castle, &foot, depth + 1) {
            self.pending.push(self.pieces.len());
            self.pieces.push(piece);
        }
    }

    /// `addChildren`.
    fn grow(&mut self, at: usize) {
        use Side::{Forward, Left, Right};
        match self.pieces[at].kind {
            Kind::Start | Kind::BridgeCrossing => {
                self.child(at, Forward(8, 3), false);
                self.child(at, Left(3, 8), false);
                self.child(at, Right(3, 8), false);
            }
            Kind::BridgeStraight => self.child(at, Forward(1, 3), false),
            Kind::RoomCrossing => {
                self.child(at, Forward(2, 0), false);
                self.child(at, Left(0, 2), false);
                self.child(at, Right(0, 2), false);
            }
            Kind::StairsRoom => self.child(at, Right(6, 2), false),
            Kind::Entrance => self.child(at, Forward(5, 3), true),
            Kind::Corridor | Kind::CorridorStairs => self.child(at, Forward(1, 0), true),
            Kind::Crossing => {
                self.child(at, Forward(1, 0), true);
                self.child(at, Left(0, 1), true);
                self.child(at, Right(0, 1), true);
            }
            Kind::RightTurn { .. } => self.child(at, Right(0, 1), true),
            Kind::LeftTurn { .. } => self.child(at, Left(0, 1), true),
            Kind::Balcony => {
                let facing = self.pieces[at].frame.orientation;
                let z = match facing {
                    Some(Direction::West | Direction::North) => 5,
                    _ => 1,
                };
                let castle = self.random.next_int_bounded(8) > 0;
                self.child(at, Left(0, z), castle);
                let castle = self.random.next_int_bounded(8) > 0;
                self.child(at, Right(0, z), castle);
            }
            Kind::StalkRoom => {
                self.child(at, Forward(5, 3), true);
                self.child(at, Forward(5, 11), true);
            }
            Kind::MonsterThrone | Kind::EndFiller { .. } => {}
        }
    }
}

/// `generatePieces`: the fortress of chunk `(cx, cz)`, moved between y 48 and 70.
pub(crate) fn layout(
    mut random: LegacyRandom,
    (cx, cz): (i32, i32),
) -> Vec<Rc<dyn StructurePiece>> {
    let facing = HORIZONTAL[java::index(random.next_int_bounded(4))];
    let corner = [cx * 16 + 2, 64, cz * 16 + 2];
    let start = Piece {
        kind: Kind::Start,
        frame: Frame::new(
            Frame::oriented_box(corner, facing, [19, 10, 19]),
            Some(facing),
            0,
        ),
    };
    let mut builder = Builder {
        random,
        pieces: vec![start],
        pending: Vec::new(),
        bridge: BRIDGE.to_vec(),
        castle: CASTLE.to_vec(),
        previous: None,
    };
    builder.grow(0);
    while !builder.pending.is_empty() {
        let pick = builder
            .random
            .next_int_bounded(java::count(builder.pending.len()));
        let next = builder.pending.remove(java::index(pick));
        builder.grow(next);
    }
    move_inside(&mut builder, 48, 70);
    builder
        .pieces
        .into_iter()
        .map(|p| -> Rc<dyn StructurePiece> { Rc::new(p) })
        .collect()
}

/// `StructurePiecesBuilder.moveInsideHeights`.
fn move_inside(builder: &mut Builder, lowest: i32, highest: i32) {
    let Some(all) = builder
        .pieces
        .iter()
        .map(|p| p.frame.bbox())
        .reduce(BBox::union)
    else {
        return;
    };
    let room = highest - lowest + 1 - all.y_span();
    let bottom = if room > 1 {
        lowest + builder.random.next_int_bounded(room)
    } else {
        lowest
    };
    for piece in &builder.pieces {
        piece.frame.move_by([0, bottom - all.min[1], 0]);
    }
}
