//! The box of each shaft piece, and whether it fits.

use super::{Builder, Kind};
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::structure::geom::{BBox, Direction, Pos};

/// A box `length` blocks long from the foot in `direction`, `width` blocks to either side
/// as `(low, high)` and from `down` to `up`.
fn reach(
    foot: Pos,
    direction: Direction,
    length: i32,
    (low, high): (i32, i32),
    (down, up): (i32, i32),
) -> BBox {
    let far = length - 1;
    let (x, z) = match direction {
        Direction::South => ((low, high), (0, far)),
        Direction::West => ((-far, 0), (low, high)),
        Direction::East => ((0, far), (low, high)),
        _ => ((low, high), (-far, 0)),
    };
    BBox {
        min: [x.0, down, z.0],
        max: [x.1, up, z.1],
    }
    .moved(foot)
}

impl Builder {
    fn free(&self, b: BBox) -> Option<BBox> {
        (!self.pieces.iter().any(|p| p.bbox.intersects(&b))).then_some(b)
    }

    fn crossing(&mut self, foot: Pos, direction: Direction) -> Option<(Kind, BBox)> {
        let up = if self.random.next_int_bounded(4) == 0 {
            6
        } else {
            2
        };
        let b = self.free(reach(foot, direction, 5, (-1, 3), (0, up)))?;
        let kind = Kind::Crossing {
            facing: direction,
            two_floors: b.y_span() > 3,
        };
        Some((kind, b))
    }

    fn corridor(&mut self, foot: Pos, direction: Direction) -> Option<(Kind, BBox)> {
        let sections = self.random.next_int_bounded(3) + 2;
        let b = (1..=sections)
            .rev()
            .find_map(|n| self.free(reach(foot, direction, n * 5, (0, 2), (0, 2))))?;
        let rails = self.random.next_int_bounded(3) == 0;
        let spiders = !rails && self.random.next_int_bounded(23) == 0;
        let kind = Kind::Corridor {
            facing: direction,
            rails,
            spiders,
        };
        Some((kind, b))
    }

    /// `createRandomShaftPiece`.
    pub(super) fn shaft(&mut self, foot: Pos, direction: Direction) -> Option<(Kind, BBox)> {
        let choice = self.random.next_int_bounded(100);
        if choice >= 80 {
            self.crossing(foot, direction)
        } else if choice >= 70 {
            let b = self.free(reach(foot, direction, 9, (0, 2), (-5, 2)))?;
            Some((Kind::Stairs(direction), b))
        } else {
            self.corridor(foot, direction)
        }
    }
}
