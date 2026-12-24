//! The shapes of a rail and the two neighbours that each shape joins.

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::{Direction, offset};

/// The `shape` property of a rail, in the order of the codes of the state table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum RailShape {
    #[default]
    NorthSouth,
    EastWest,
    AscendingEast,
    AscendingWest,
    AscendingNorth,
    AscendingSouth,
    SouthEast,
    SouthWest,
    NorthWest,
    NorthEast,
}

const NAMES: [(RailShape, &str); 10] = [
    (RailShape::NorthSouth, "north_south"),
    (RailShape::EastWest, "east_west"),
    (RailShape::AscendingEast, "ascending_east"),
    (RailShape::AscendingWest, "ascending_west"),
    (RailShape::AscendingNorth, "ascending_north"),
    (RailShape::AscendingSouth, "ascending_south"),
    (RailShape::SouthEast, "south_east"),
    (RailShape::SouthWest, "south_west"),
    (RailShape::NorthWest, "north_west"),
    (RailShape::NorthEast, "north_east"),
];

impl RailShape {
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        NAMES.iter().find(|(_, n)| *n == name).map(|(s, _)| *s)
    }

    /// The side that the rail climbs towards.
    pub(crate) fn ascends(self) -> Option<Direction> {
        match self {
            Self::AscendingEast => Some(Direction::East),
            Self::AscendingWest => Some(Direction::West),
            Self::AscendingNorth => Some(Direction::North),
            Self::AscendingSouth => Some(Direction::South),
            _ => None,
        }
    }

    /// The two positions that a rail of this shape at `pos` leads to
    /// (`RailState.updateConnections`).
    pub(crate) fn connections(self, pos: BlockPos) -> [BlockPos; 2] {
        use Direction::{East, North, South, Up, West};
        let to = |d| offset(pos, d);
        let above = |d| offset(to(d), Up);
        match self {
            Self::NorthSouth => [to(North), to(South)],
            Self::EastWest => [to(West), to(East)],
            Self::AscendingEast => [to(West), above(East)],
            Self::AscendingWest => [above(West), to(East)],
            Self::AscendingNorth => [above(North), to(South)],
            Self::AscendingSouth => [to(North), above(South)],
            Self::SouthEast => [to(East), to(South)],
            Self::SouthWest => [to(West), to(South)],
            Self::NorthWest => [to(West), to(North)],
            Self::NorthEast => [to(East), to(North)],
        }
    }
}
