//! `PieceWeight`: how often each room is drawn and how many of it a stronghold may have.

/// The rooms that are drawn by weight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    Straight,
    Prison,
    LeftTurn,
    RightTurn,
    Room,
    StraightStairs,
    Stairs,
    Crossing,
    ChestCorridor,
    Library,
    Portal,
}

#[derive(Clone, Copy)]
pub(super) struct Weight {
    pub(super) shape: Shape,
    pub(super) chance: i32,
    /// How many there may be; 0 for any number.
    max: i32,
    pub(super) placed: i32,
}

impl Weight {
    /// `isValid`: another one may still be placed.
    pub(super) fn open(&self) -> bool {
        self.max == 0 || self.placed < self.max
    }

    /// `doPlace`.
    pub(super) fn allows(&self, depth: i32) -> bool {
        let deep_enough = match self.shape {
            Shape::Library => depth > 4,
            Shape::Portal => depth > 5,
            _ => true,
        };
        self.open() && deep_enough
    }

    /// Whether a limited room is still to come.
    pub(super) fn wanted(&self) -> bool {
        self.max > 0 && self.placed < self.max
    }
}

/// `STRONGHOLD_PIECE_WEIGHTS`.
pub(super) fn weights() -> Vec<Weight> {
    [
        (Shape::Straight, 40, 0),
        (Shape::Prison, 5, 5),
        (Shape::LeftTurn, 20, 0),
        (Shape::RightTurn, 20, 0),
        (Shape::Room, 10, 6),
        (Shape::StraightStairs, 5, 5),
        (Shape::Stairs, 5, 5),
        (Shape::Crossing, 5, 4),
        (Shape::ChestCorridor, 5, 4),
        (Shape::Library, 10, 2),
        (Shape::Portal, 20, 1),
    ]
    .into_iter()
    .map(|(shape, chance, max)| Weight {
        shape,
        chance,
        max,
        placed: 0,
    })
    .collect()
}
