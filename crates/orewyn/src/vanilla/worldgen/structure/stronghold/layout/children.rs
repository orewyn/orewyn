//! Where each piece's doors lead, and which room is drawn behind one.

use super::{Builder, Kind};
use crate::vanilla::worldgen::structure::geom::{Direction, Pos};
use crate::vanilla::worldgen::structure::stronghold::weights::Shape;

/// How far a room's door may be from the start's corner, and how deep the layout goes.
const RANGE: i32 = 112;
const MAX_DEPTH: i32 = 50;

#[derive(Clone, Copy)]
enum Side {
    Forward,
    Left,
    Right,
}

impl Builder {
    /// `addChildren` of the piece at `index`.
    pub(super) fn children(&mut self, index: usize) {
        use Side::{Forward, Left, Right};
        let facing = self.pieces[index].frame.orientation;
        // `zOffA` and `zOffB` of the five crossing count from its other end when it faces
        // west or north.
        let flipped = matches!(facing, Some(Direction::West | Direction::North));
        let (near, far) = if flipped { (5, 3) } else { (3, 5) };
        // A turn that faces north or east opens on the side it is named after.
        let ahead = matches!(facing, Some(Direction::North | Direction::East));
        let exits: &[(bool, Side, i32, i32)] = &match self.pieces[index].kind {
            Kind::Start => {
                self.imposed = Some(Shape::Crossing);
                [(true, Forward, 1, 1)].to_vec()
            }
            Kind::Stairs | Kind::Prison | Kind::StraightStairs | Kind::ChestCorridor => {
                [(true, Forward, 1, 1)].to_vec()
            }
            Kind::Straight { left, right } => [
                (true, Forward, 1, 1),
                (left, Left, 1, 2),
                (right, Right, 1, 2),
            ]
            .to_vec(),
            Kind::LeftTurn => [(true, if ahead { Left } else { Right }, 1, 1)].to_vec(),
            Kind::RightTurn => [(true, if ahead { Right } else { Left }, 1, 1)].to_vec(),
            Kind::Room { .. } => [
                (true, Forward, 4, 1),
                (true, Left, 1, 4),
                (true, Right, 1, 4),
            ]
            .to_vec(),
            Kind::Crossing {
                left_low,
                left_high,
                right_low,
                right_high,
            } => [
                (true, Forward, 5, 1),
                (left_low, Left, near, 1),
                (left_high, Left, far, 7),
                (right_low, Right, near, 1),
                (right_high, Right, far, 7),
            ]
            .to_vec(),
            Kind::Library { .. } | Kind::Portal | Kind::Filler { .. } => Vec::new(),
        };
        for &(open, side, a, b) in exits {
            if open {
                let (foot, direction) = self.door(index, side, a, b);
                self.add(foot, direction, self.pieces[index].frame.depth);
            }
        }
    }

    /// `generateSmallDoorChildForward`, `Left` and `Right`: the foot of the door and the way
    /// it leads. Forward takes `(across, up)`; the sides take `(up, along)`, but the five
    /// crossing hands them `(height, up)` in the same two places.
    fn door(&self, index: usize, side: Side, a: i32, b: i32) -> (Pos, Direction) {
        let frame = &self.pieces[index].frame;
        let facing = frame.orientation.unwrap_or(Direction::North);
        let ([x0, y0, z0], [x1, _, z1]) = (frame.bbox().min, frame.bbox().max);
        let along_z = matches!(facing, Direction::North | Direction::South);
        match side {
            Side::Forward => {
                let foot = match facing {
                    Direction::South => [x0 + a, y0 + b, z1 + 1],
                    Direction::West => [x0 - 1, y0 + b, z0 + a],
                    Direction::East => [x1 + 1, y0 + b, z0 + a],
                    _ => [x0 + a, y0 + b, z0 - 1],
                };
                (foot, facing)
            }
            Side::Left if along_z => ([x0 - 1, y0 + a, z0 + b], Direction::West),
            Side::Left => ([x0 + b, y0 + a, z0 - 1], Direction::North),
            Side::Right if along_z => ([x1 + 1, y0 + a, z0 + b], Direction::East),
            Side::Right => ([x0 + b, y0 + a, z1 + 1], Direction::South),
        }
    }

    /// `generateAndAddPiece` behind the door at `foot` of a piece at `depth`.
    fn add(&mut self, foot: Pos, direction: Direction, depth: i32) {
        let start = self.pieces[0].frame.bbox().min;
        let near = (foot[0] - start[0]).abs() <= RANGE && (foot[2] - start[2]).abs() <= RANGE;
        if depth > MAX_DEPTH || !near {
            return;
        }
        if let Some(piece) = self.draw(foot, direction, depth + 1) {
            self.pending.push(self.pieces.len());
            self.pieces.push(piece);
        }
    }
}
