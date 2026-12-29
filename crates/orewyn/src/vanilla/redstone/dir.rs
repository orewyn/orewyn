//! The six block directions, in the orders that vanilla iterates them.

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::behaviour::Side;

/// A block face or step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Direction {
    /// Towards smaller y.
    Down,
    /// Towards larger y.
    Up,
    /// Towards smaller z.
    #[default]
    North,
    /// Towards larger z.
    South,
    /// Towards smaller x.
    West,
    /// Towards larger x.
    East,
}

impl Direction {
    /// Every direction, in vanilla's order.
    pub const ALL: [Self; 6] = [
        Self::Down,
        Self::Up,
        Self::North,
        Self::South,
        Self::West,
        Self::East,
    ];
    /// The horizontal directions, in the order of vanilla's horizontal plane.
    pub const HORIZONTAL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];
    /// The order in which vanilla notifies the neighbours of a position. A host must use it.
    // test surface: a host owes this order, and the tests' host follows it.
    pub const UPDATE_ORDER: [Self; 6] = [
        Self::West,
        Self::East,
        Self::Down,
        Self::Up,
        Self::North,
        Self::South,
    ];
    /// The order in which vanilla sends shape updates to neighbours. A host must use it.
    pub const SHAPE_ORDER: [Self; 6] = [
        Self::West,
        Self::East,
        Self::North,
        Self::South,
        Self::Down,
        Self::Up,
    ];

    /// The other way.
    #[must_use]
    pub fn opposite(self) -> Self {
        match self {
            Self::Down => Self::Up,
            Self::Up => Self::Down,
            Self::North => Self::South,
            Self::South => Self::North,
            Self::West => Self::East,
            Self::East => Self::West,
        }
    }

    /// A quarter turn clockwise, seen from above. Vertical directions stay.
    #[must_use]
    pub fn clockwise(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
            vertical => vertical,
        }
    }

    /// Whether both lie on one axis.
    #[must_use]
    pub fn same_axis(self, other: Self) -> bool {
        self == other || self == other.opposite()
    }

    /// The side that faces this way.
    pub(crate) fn side(self) -> Side {
        match self {
            Self::Down => Side::Down,
            Self::Up => Side::Up,
            Self::North => Side::North,
            Self::South => Side::South,
            Self::West => Side::West,
            Self::East => Side::East,
        }
    }

    /// The name in a block state property.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Up => "up",
            Self::North => "north",
            Self::South => "south",
            Self::West => "west",
            Self::East => "east",
        }
    }

    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.name() == name)
    }
}

/// The position one block away in `dir`.
#[must_use]
pub fn offset(pos: BlockPos, dir: Direction) -> BlockPos {
    let (dx, dy, dz) = match dir {
        Direction::Down => (0, -1, 0),
        Direction::Up => (0, 1, 0),
        Direction::North => (0, 0, -1),
        Direction::South => (0, 0, 1),
        Direction::West => (-1, 0, 0),
        Direction::East => (1, 0, 0),
    };
    BlockPos {
        x: pos.x.wrapping_add(dx),
        y: pos.y.wrapping_add(dy),
        z: pos.z.wrapping_add(dz),
    }
}
