//! How a fortress grows from its start crossing: pieces drawn by weight and joined at the
//! open ends of earlier ones.

use std::rc::Rc;

use super::super::coded::Frame;
use super::super::geom::{BBox, Direction};
use super::super::piece::StructurePiece;
use super::{Kind, Piece};
use crate::worldgen::random::{LegacyRandom, RandomSource};

/// `Direction.Plane.HORIZONTAL`.
const HORIZONTAL: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];

/// `PieceWeight`: a piece type that may still be drawn.
#[derive(Clone, Copy)]
struct Weight {
    kind: Kind,
    chance: i32,
    placed: u32,
    /// 0 for no limit.
    max: u32,
    in_row: bool,
}

const fn weight(kind: Kind, chance: i32, max: u32, in_row: bool) -> Weight {
    Weight {
        kind,
        chance,
        placed: 0,
        max,
        in_row,
    }
}

const BRIDGE: [Weight; 6] = [
    weight(Kind::BridgeStraight, 30, 0, true),
    weight(Kind::BridgeCrossing, 10, 4, false),
    weight(Kind::RoomCrossing, 10, 4, false),
    weight(Kind::StairsRoom, 10, 3, false),
    weight(Kind::MonsterThrone, 5, 2, false),
    weight(Kind::Entrance, 5, 1, false),
];

const CASTLE: [Weight; 7] = [
    weight(Kind::Corridor, 25, 0, true),
    weight(Kind::Crossing, 15, 5, false),
    weight(Kind::RightTurn { chest: false }, 5, 10, false),
    weight(Kind::LeftTurn { chest: false }, 5, 10, false),
    weight(Kind::CorridorStairs, 10, 3, true),
    weight(Kind::Balcony, 7, 2, false),
    weight(Kind::StalkRoom, 5, 2, false),
];

/// A side of a piece that another piece is joined to.
#[derive(Clone, Copy)]
enum Side {
    /// `generateChildForward(xOff, yOff)`.
    Forward(i32, i32),
    /// `generateChildLeft(yOff, zOff)`.
    Left(i32, i32),
    /// `generateChildRight(yOff, zOff)`.
    Right(i32, i32),
}

/// Where the child of a piece stands, and which way it faces.
struct Foot {
    at: [i32; 3],
    facing: Direction,
}

fn foot(parent: BBox, facing: Direction, side: Side) -> Foot {
    let [x0, y0, z0] = parent.min;
    let [x1, _, z1] = parent.max;
    let along_z = matches!(facing, Direction::North | Direction::South);
    let (at, facing) = match side {
        Side::Forward(x_off, y_off) => {
            let y = y0 + y_off;
            let at = match facing {
                Direction::North => [x0 + x_off, y, z0 - 1],
                Direction::South => [x0 + x_off, y, z1 + 1],
                Direction::West => [x0 - 1, y, z0 + x_off],
                _ => [x1 + 1, y, z0 + x_off],
            };
            (at, facing)
        }
        Side::Left(y_off, z_off) if along_z => ([x0 - 1, y0 + y_off, z0 + z_off], Direction::West),
        Side::Left(y_off, z_off) => ([x0 + z_off, y0 + y_off, z0 - 1], Direction::North),
        Side::Right(y_off, z_off) if along_z => ([x1 + 1, y0 + y_off, z0 + z_off], Direction::East),
        Side::Right(y_off, z_off) => ([x0 + z_off, y0 + y_off, z1 + 1], Direction::South),
    };
    Foot { at, facing }
}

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

/// `BoundingBox.orientBox`.
fn orient_box(foot: &Foot, [ox, oy, oz]: [i32; 3], [w, h, d]: [i32; 3]) -> BBox {
    let [x, y, z] = foot.at;
    let min = match foot.facing {
        Direction::North => [x + ox, y + oy, z - d + 1 + oz],
        Direction::West => [x - d + 1 + oz, y + oy, z + ox],
        Direction::East => [x + oz, y + oy, z + ox],
        _ => [x + ox, y + oy, z + oz],
    };
    Frame::oriented_box(min, foot.facing, [w, h, d])
}

/// `generatePieces`: the fortress of chunk `(cx, cz)`, moved between y 48 and 70.
pub(crate) fn layout(
    mut random: LegacyRandom,
    (cx, cz): (i32, i32),
) -> Vec<Rc<dyn StructurePiece>> {
    let facing = HORIZONTAL[random.next_int_bounded(4) as usize];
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
            .next_int_bounded(builder.pending.len() as i32);
        let next = builder.pending.remove(pick as usize);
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
