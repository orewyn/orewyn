//! Block boxes and directions, as `BoundingBox` and `Direction` compute them.

/// A block position.
pub type Pos = [i32; 3];

pub use super::turn::{Mirror, Rotation};
/// A block direction: the one type of the features and the structures.
pub use crate::vanilla::worldgen::features::Dir as Direction;

/// An inclusive box of blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BBox {
    /// The lowest corner.
    pub min: Pos,
    /// The highest corner.
    pub max: Pos,
}

impl BBox {
    /// The box spanned by two corners.
    #[must_use]
    pub fn from_corners(a: Pos, b: Pos) -> Self {
        Self {
            min: [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])],
            max: [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])],
        }
    }

    /// Moves the box.
    #[must_use]
    pub fn moved(self, d: Pos) -> Self {
        Self {
            min: add(self.min, d),
            max: add(self.max, d),
        }
    }

    /// The smallest box that holds both.
    #[must_use]
    pub fn union(self, o: Self) -> Self {
        Self {
            min: [0, 1, 2].map(|a| self.min[a].min(o.min[a])),
            max: [0, 1, 2].map(|a| self.max[a].max(o.max[a])),
        }
    }

    /// Whether the position is inside.
    #[must_use]
    pub fn contains(&self, p: Pos) -> bool {
        (0..3).all(|a| p[a] >= self.min[a] && p[a] <= self.max[a])
    }

    /// Whether the two boxes share a block.
    #[must_use]
    pub fn intersects(&self, o: &Self) -> bool {
        (0..3).all(|a| self.max[a] >= o.min[a] && self.min[a] <= o.max[a])
    }

    /// Whether `o` lies wholly inside.
    #[must_use]
    pub fn encloses(&self, o: &Self) -> bool {
        (0..3).all(|a| o.min[a] >= self.min[a] && o.max[a] <= self.max[a])
    }

    /// The number of blocks along Y.
    #[must_use]
    pub fn y_span(&self) -> i32 {
        self.max[1] - self.min[1] + 1
    }
}

/// The sum of two positions.
#[must_use]
pub fn add(a: Pos, b: Pos) -> Pos {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The difference of two positions.
#[must_use]
pub fn sub(a: Pos, b: Pos) -> Pos {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
