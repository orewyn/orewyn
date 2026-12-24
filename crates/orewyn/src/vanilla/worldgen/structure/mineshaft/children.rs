//! `addChildren` of each piece, in vanilla's order of random draws.

use super::{Builder, Kind, Shaft};
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::structure::geom::{BBox, Direction, Pos};

/// The furthest a shaft starts from the room's corner.
const RANGE: i32 = 80;
const MAX_DEPTH: i32 = 8;
const SIDES: [Direction; 4] = [
    Direction::North,
    Direction::South,
    Direction::West,
    Direction::East,
];

impl Builder {
    /// `generateAndAddPiece`: a piece at `foot`, then its children. `depth` is that of the
    /// piece that asks.
    fn add(&mut self, foot: Pos, direction: Direction, depth: i32) -> Option<BBox> {
        let near =
            (foot[0] - self.origin.0).abs() <= RANGE && (foot[2] - self.origin.1).abs() <= RANGE;
        if depth > MAX_DEPTH || !near {
            return None;
        }
        let (kind, bbox) = self.shaft(foot, direction)?;
        let shaft = Shaft {
            kind,
            bbox,
            depth: depth + 1,
        };
        self.pieces.push(shaft);
        self.children(shaft);
        Some(bbox)
    }

    pub(super) fn children(&mut self, shaft: Shaft) {
        let (b, depth) = (shaft.bbox, shaft.depth);
        match shaft.kind {
            Kind::Room => self.room(b, depth),
            Kind::Corridor { facing, .. } => self.corridor_children(facing, b, depth),
            Kind::Crossing { facing, two_floors } => {
                self.crossing_children(facing, two_floors, b, depth);
            }
            Kind::Stairs(facing) => {
                let foot = match facing {
                    Direction::South => [b.min[0], b.min[1], b.max[2] + 1],
                    Direction::West => [b.min[0] - 1, b.min[1], b.min[2]],
                    Direction::East => [b.max[0] + 1, b.min[1], b.min[2]],
                    _ => [b.min[0], b.min[1], b.min[2] - 1],
                };
                self.add(foot, facing, depth);
            }
        }
    }

    /// The part of the room's wall on `side` that opens into the shaft of box `child`.
    fn entrance(room: BBox, side: Direction, child: BBox) -> BBox {
        let ([x0, _, z0], [x1, _, z1]) = (room.min, room.max);
        let ([cx0, cy0, cz0], [cx1, cy1, cz1]) = (child.min, child.max);
        let (xs, zs) = match side {
            Direction::North => ((cx0, cx1), (z0, z0 + 1)),
            Direction::South => ((cx0, cx1), (z1 - 1, z1)),
            Direction::West => ((x0, x0 + 1), (cz0, cz1)),
            _ => ((x1 - 1, x1), (cz0, cz1)),
        };
        BBox {
            min: [xs.0, cy0, zs.0],
            max: [xs.1, cy1, zs.1],
        }
    }

    fn room(&mut self, b: BBox, depth: i32) {
        let height = (b.y_span() - 4).max(1);
        for side in SIDES {
            let along = if matches!(side, Direction::North | Direction::South) {
                0
            } else {
                2
            };
            let span = b.max[along] - b.min[along] + 1;
            let mut at = 0;
            while at < span {
                at += self.random.next_int_bounded(span);
                if at + 3 > span {
                    break;
                }
                let y = b.min[1] + self.random.next_int_bounded(height) + 1;
                let foot = match side {
                    Direction::North => [b.min[0] + at, y, b.min[2] - 1],
                    Direction::South => [b.min[0] + at, y, b.max[2] + 1],
                    Direction::West => [b.min[0] - 1, y, b.min[2] + at],
                    _ => [b.max[0] + 1, y, b.min[2] + at],
                };
                if let Some(child) = self.add(foot, side, depth) {
                    self.entrances.push(Self::entrance(b, side, child));
                }
                at += 4;
            }
        }
    }

    /// Where a corridor goes on from its end: ahead, or to one of its sides.
    fn corridor_end(&mut self, facing: Direction, b: BBox, depth: i32) {
        let choice = self.random.next_int_bounded(4);
        let y = b.min[1] - 1 + self.random.next_int_bounded(3);
        let ([x0, _, z0], [x1, _, z1]) = (b.min, b.max);
        let (foot, direction) = match (facing, choice) {
            (Direction::South, 0 | 1) => ([x0, y, z1 + 1], facing),
            (Direction::South, 2) => ([x0 - 1, y, z1 - 3], Direction::West),
            (Direction::South, _) => ([x1 + 1, y, z1 - 3], Direction::East),
            (Direction::West, 0 | 1) => ([x0 - 1, y, z0], facing),
            (Direction::West, 2) => ([x0, y, z0 - 1], Direction::North),
            (Direction::West, _) => ([x0, y, z1 + 1], Direction::South),
            (Direction::East, 0 | 1) => ([x1 + 1, y, z0], facing),
            (Direction::East, 2) => ([x1 - 3, y, z0 - 1], Direction::North),
            (Direction::East, _) => ([x1 - 3, y, z1 + 1], Direction::South),
            (_, 0 | 1) => ([x0, y, z0 - 1], facing),
            (_, 2) => ([x0 - 1, y, z0], Direction::West),
            (_, _) => ([x1 + 1, y, z0], Direction::East),
        };
        self.add(foot, direction, depth);
    }

    fn corridor_children(&mut self, facing: Direction, b: BBox, depth: i32) {
        self.corridor_end(facing, b, depth);
        if depth >= MAX_DEPTH {
            return;
        }
        let along_z = matches!(facing, Direction::North | Direction::South);
        let axis = if along_z { 2 } else { 0 };
        let mut at = b.min[axis] + 3;
        while at + 3 <= b.max[axis] {
            let choice = self.random.next_int_bounded(5);
            if choice < 2 {
                let high = choice == 1;
                let (foot, direction) = match (along_z, high) {
                    (true, false) => ([b.min[0] - 1, b.min[1], at], Direction::West),
                    (true, true) => ([b.max[0] + 1, b.min[1], at], Direction::East),
                    (false, false) => ([at, b.min[1], b.min[2] - 1], Direction::North),
                    (false, true) => ([at, b.min[1], b.max[2] + 1], Direction::South),
                };
                self.add(foot, direction, depth + 1);
            }
            at += 5;
        }
    }

    fn crossing_children(&mut self, facing: Direction, two_floors: bool, b: BBox, depth: i32) {
        let [x, y, z] = b.min;
        let exit = |direction: Direction, y: i32| match direction {
            Direction::North => [x + 1, y, z - 1],
            Direction::South => [x + 1, y, b.max[2] + 1],
            Direction::West => [x - 1, y, z + 1],
            _ => [b.max[0] + 1, y, z + 1],
        };
        // The exits of the lower floor: every side but the one it came from.
        let lower = match facing {
            Direction::South => [Direction::South, Direction::West, Direction::East],
            Direction::West => [Direction::North, Direction::South, Direction::West],
            Direction::East => [Direction::North, Direction::South, Direction::East],
            _ => [Direction::North, Direction::West, Direction::East],
        };
        for direction in lower {
            self.add(exit(direction, y), direction, depth);
        }
        if two_floors {
            for direction in [
                Direction::North,
                Direction::West,
                Direction::East,
                Direction::South,
            ] {
                if self.random.next_boolean() {
                    self.add(exit(direction, y + 4), direction, depth);
                }
            }
        }
    }
}
