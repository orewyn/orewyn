//! The piece types that a fortress draws from, with their weights and limits.

use super::Kind;

/// `PieceWeight`: a piece type that may still be drawn.
#[derive(Clone, Copy)]
pub(super) struct Weight {
    pub(super) kind: Kind,
    pub(super) chance: i32,
    pub(super) placed: u32,
    /// 0 for no limit.
    pub(super) max: u32,
    pub(super) in_row: bool,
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

pub(super) const BRIDGE: [Weight; 6] = [
    weight(Kind::BridgeStraight, 30, 0, true),
    weight(Kind::BridgeCrossing, 10, 4, false),
    weight(Kind::RoomCrossing, 10, 4, false),
    weight(Kind::StairsRoom, 10, 3, false),
    weight(Kind::MonsterThrone, 5, 2, false),
    weight(Kind::Entrance, 5, 1, false),
];

pub(super) const CASTLE: [Weight; 7] = [
    weight(Kind::Corridor, 25, 0, true),
    weight(Kind::Crossing, 15, 5, false),
    weight(Kind::RightTurn { chest: false }, 5, 10, false),
    weight(Kind::LeftTurn { chest: false }, 5, 10, false),
    weight(Kind::CorridorStairs, 10, 3, true),
    weight(Kind::Balcony, 7, 2, false),
    weight(Kind::StalkRoom, 5, 2, false),
];
