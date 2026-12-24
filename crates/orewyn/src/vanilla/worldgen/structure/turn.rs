//! `Rotation` and `Mirror`: how a template or a piece is turned.

use super::geom::{BBox, Direction, Pos};

/// A rotation around Y, in vanilla's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rotation {
    /// No rotation.
    None,
    /// A quarter turn clockwise.
    Clockwise90,
    /// A half turn.
    Clockwise180,
    /// A quarter turn counterclockwise.
    Counterclockwise90,
}

impl Rotation {
    /// Every rotation, in `Rotation.values()` order.
    pub const ALL: [Self; 4] = [
        Self::None,
        Self::Clockwise90,
        Self::Clockwise180,
        Self::Counterclockwise90,
    ];

    /// `getRotated`: this turn followed by `next`.
    #[must_use]
    pub fn then(self, next: Self) -> Self {
        Self::ALL[(self as usize + next as usize) % 4]
    }

    /// The name that pieces save (`Rotation.LEGACY_CODEC`).
    #[must_use]
    pub fn saved_name(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::Clockwise90 => "CLOCKWISE_90",
            Self::Clockwise180 => "CLOCKWISE_180",
            Self::Counterclockwise90 => "COUNTERCLOCKWISE_90",
        }
    }

    /// The position turned about the origin (`StructureTemplate.transform`, no mirror).
    #[must_use]
    pub fn apply(self, [x, y, z]: Pos) -> Pos {
        match self {
            Self::None => [x, y, z],
            Self::Clockwise90 => [-z, y, x],
            Self::Clockwise180 => [-x, y, -z],
            Self::Counterclockwise90 => [z, y, -x],
        }
    }

    /// The direction turned.
    #[must_use]
    pub fn turn(self, d: Direction) -> Direction {
        match self {
            Self::None => d,
            Self::Clockwise90 => d.clockwise(),
            Self::Clockwise180 => d.clockwise().clockwise(),
            Self::Counterclockwise90 => d.clockwise().clockwise().clockwise(),
        }
    }

    /// The size of a box of `size` after the turn.
    #[must_use]
    pub fn size(self, [x, y, z]: Pos) -> Pos {
        match self {
            Self::Clockwise90 | Self::Counterclockwise90 => [z, y, x],
            Self::None | Self::Clockwise180 => [x, y, z],
        }
    }

    /// The box of a template of `size` placed at `pos` (`StructureTemplate.getBoundingBox`).
    #[must_use]
    pub fn template_box(self, pos: Pos, size: Pos) -> BBox {
        let far = self.apply([size[0] - 1, size[1] - 1, size[2] - 1]);
        BBox::from_corners([0, 0, 0], far).moved(pos)
    }
}

/// `Mirror`: the flip a template or a piece applies before it turns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mirror {
    /// No flip.
    #[default]
    None,
    /// `left_right`: north and south swap.
    LeftRight,
    /// `front_back`: west and east swap.
    FrontBack,
}

impl Mirror {
    /// The name that pieces save (`Mirror.LEGACY_CODEC`).
    #[must_use]
    pub fn saved_name(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::LeftRight => "LEFT_RIGHT",
            Self::FrontBack => "FRONT_BACK",
        }
    }

    /// The position flipped about the origin.
    #[must_use]
    pub fn apply(self, [x, y, z]: Pos) -> Pos {
        match self {
            Self::None => [x, y, z],
            Self::LeftRight => [x, y, -z],
            Self::FrontBack => [-x, y, z],
        }
    }

    /// Whether the flip reverses a direction.
    #[must_use]
    pub fn flips(self, d: Direction) -> bool {
        match self {
            Self::None => false,
            Self::LeftRight => matches!(d, Direction::North | Direction::South),
            Self::FrontBack => matches!(d, Direction::West | Direction::East),
        }
    }

    /// The direction flipped.
    #[must_use]
    pub fn turn(self, d: Direction) -> Direction {
        if self.flips(d) { d.opposite() } else { d }
    }
}
