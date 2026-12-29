//! The six sides of a block.

use crate::world::behaviour::Pos;

/// A side of a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[allow(missing_docs, reason = "the names are the sides")]
pub enum Side {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Side {
    /// The six sides, as vanilla numbers them.
    pub const ALL: [Self; 6] = [
        Self::Down,
        Self::Up,
        Self::North,
        Self::South,
        Self::West,
        Self::East,
    ];

    /// The order in which vanilla sends neighbour changes.
    pub const NEIGHBOUR_ORDER: [Self; 6] = [
        Self::West,
        Self::East,
        Self::Down,
        Self::Up,
        Self::North,
        Self::South,
    ];

    /// The order in which vanilla sends shape updates (`UPDATE_SHAPE_ORDER`).
    pub const SHAPE_ORDER: [Self; 6] = [
        Self::West,
        Self::East,
        Self::North,
        Self::South,
        Self::Down,
        Self::Up,
    ];

    /// The other side.
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::Down => Self::Up,
            Self::Up => Self::Down,
            Self::North => Self::South,
            Self::South => Self::North,
            Self::West => Self::East,
            Self::East => Self::West,
        }
    }

    /// The position next to `[x, y, z]` on this side.
    #[must_use]
    pub const fn from(self, [x, y, z]: Pos) -> Pos {
        match self {
            Self::Down => [x, y.saturating_sub(1), z],
            Self::Up => [x, y.saturating_add(1), z],
            Self::North => [x, y, z.saturating_sub(1)],
            Self::South => [x, y, z.saturating_add(1)],
            Self::West => [x.saturating_sub(1), y, z],
            Self::East => [x.saturating_add(1), y, z],
        }
    }
}
