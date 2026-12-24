//! `generatePieceFromSmallDoor`: the draw of a room and the box of each.

use super::{Builder, Kind};
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::structure::coded::Frame;
use crate::vanilla::worldgen::structure::geom::{BBox, Direction, Pos};
use crate::vanilla::worldgen::structure::stronghold::door::Door;
use crate::vanilla::worldgen::structure::stronghold::piece::Piece;
use crate::vanilla::worldgen::structure::stronghold::weights::{Shape, Weight};

/// Rooms must lie above this.
const LOWEST_Y: i32 = 10;

impl Builder {
    pub(super) fn draw(&mut self, foot: Pos, direction: Direction, depth: i32) -> Option<Piece> {
        if !self.weights.iter().any(Weight::wanted) {
            return None;
        }
        if let Some(shape) = self.imposed.take()
            && let Some(piece) = self.create(shape, foot, direction, depth)
        {
            return Some(piece);
        }
        let total: i32 = self.weights.iter().map(|w| w.chance).sum();
        for _ in 0..5 {
            let mut choice = self.random.next_int_bounded(total);
            // A room that does not fit hands the draw to the next in the list.
            for at in 0..self.weights.len() {
                let weight = self.weights[at];
                choice -= weight.chance;
                if choice >= 0 {
                    continue;
                }
                if !weight.allows(depth) || self.previous == Some(weight.shape) {
                    break;
                }
                if let Some(piece) = self.create(weight.shape, foot, direction, depth) {
                    self.weights[at].placed += 1;
                    self.previous = Some(weight.shape);
                    if !self.weights[at].open() {
                        self.weights.remove(at);
                    }
                    return Some(piece);
                }
            }
        }
        self.filler(foot, direction, depth)
    }

    /// The box of `size` behind the door, `None` when it is too low or meets another piece.
    fn fits(&self, foot: Pos, offset: Pos, size: Pos, direction: Direction) -> Option<BBox> {
        let bbox = BBox::oriented(foot, offset, size, direction);
        let free = !self.pieces.iter().any(|p| p.frame.bbox().intersects(&bbox));
        (bbox.min[1] > LOWEST_Y && free).then_some(bbox)
    }

    fn create(
        &mut self,
        shape: Shape,
        foot: Pos,
        direction: Direction,
        depth: i32,
    ) -> Option<Piece> {
        let (offset, size) = match shape {
            Shape::Straight | Shape::ChestCorridor => ([-1, -1, 0], [5, 5, 7]),
            Shape::Prison => ([-1, -1, 0], [9, 5, 11]),
            Shape::LeftTurn | Shape::RightTurn => ([-1, -1, 0], [5, 5, 5]),
            Shape::Room => ([-4, -1, 0], [11, 7, 11]),
            Shape::StraightStairs => ([-1, -7, 0], [5, 11, 8]),
            Shape::Stairs => ([-1, -7, 0], [5, 11, 5]),
            Shape::Crossing => ([-4, -3, 0], [10, 9, 11]),
            Shape::Library => ([-4, -1, 0], [14, 11, 15]),
            Shape::Portal => ([-4, -1, 0], [11, 8, 16]),
        };
        let mut bbox = self.fits(foot, offset, size, direction);
        if shape == Shape::Library && bbox.is_none() {
            bbox = self.fits(foot, offset, [14, 6, 15], direction);
        }
        let bbox = bbox?;
        let (kind, door) = self.furnish(shape, bbox);
        Some(Piece {
            frame: Frame::new(bbox, Some(direction), depth),
            kind,
            door,
        })
    }

    /// What the constructor of a room draws: its door and then its own choices.
    fn furnish(&mut self, shape: Shape, bbox: BBox) -> (Kind, Door) {
        if shape == Shape::Portal {
            return (Kind::Portal, Door::Opening);
        }
        let random = &mut self.random;
        let door = Door::draw(random);
        let kind = match shape {
            Shape::Straight => Kind::Straight {
                left: random.next_int_bounded(2) == 0,
                right: random.next_int_bounded(2) == 0,
            },
            Shape::Prison => Kind::Prison,
            Shape::LeftTurn => Kind::LeftTurn,
            Shape::RightTurn => Kind::RightTurn,
            Shape::Room => Kind::Room {
                furniture: random.next_int_bounded(5),
            },
            Shape::StraightStairs => Kind::StraightStairs,
            Shape::Stairs => Kind::Stairs,
            Shape::Crossing => Kind::Crossing {
                left_low: random.next_boolean(),
                left_high: random.next_boolean(),
                right_low: random.next_boolean(),
                right_high: random.next_int_bounded(3) > 0,
            },
            Shape::ChestCorridor => Kind::ChestCorridor,
            Shape::Library => Kind::Library {
                tall: bbox.y_span() > 6,
            },
            Shape::Portal => Kind::Portal,
        };
        (kind, door)
    }

    /// `FillerCorridor`: a stub up to the piece that is in the way.
    fn filler(&self, foot: Pos, direction: Direction, depth: i32) -> Option<Piece> {
        let stub = |length| BBox::oriented(foot, [-1, -1, 0], [5, 5, length], direction);
        let full = stub(4);
        let hit = self
            .pieces
            .iter()
            .map(|p| p.frame.bbox())
            .find(|b| b.intersects(&full))?;
        if hit.min[1] != full.min[1] {
            return None;
        }
        let length = (1..=2).rev().find(|&l| !hit.intersects(&stub(l)))?;
        let bbox = stub(length + 1);
        let along_z = matches!(direction, Direction::North | Direction::South);
        let axis = if along_z { 2 } else { 0 };
        (bbox.min[1] > 1).then(|| Piece {
            frame: Frame::new(bbox, Some(direction), depth),
            kind: Kind::Filler {
                steps: bbox.max[axis] - bbox.min[axis] + 1,
            },
            door: Door::Opening,
        })
    }
}
