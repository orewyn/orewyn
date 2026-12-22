//! Block boxes and rotations, as `BoundingBox` and `Rotation` compute them.

/// A block position.
pub type Pos = [i32; 3];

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

    /// The box grown by `by` blocks on every side.
    #[must_use]
    pub fn inflated(self, by: i32) -> Self {
        Self {
            min: self.min.map(|v| v - by),
            max: self.max.map(|v| v + by),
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

    /// Whether the box meets the columns of chunk `(cx, cz)`, grown by `margin` blocks.
    #[must_use]
    pub fn meets_chunk(&self, cx: i32, cz: i32, margin: i32) -> bool {
        let (x, z) = (cx * 16, cz * 16);
        self.max[0] >= x - margin
            && self.min[0] <= x + 15 + margin
            && self.max[2] >= z - margin
            && self.min[2] <= z + 15 + margin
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

/// A block direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// -Y.
    Down,
    /// +Y.
    Up,
    /// -Z.
    North,
    /// +Z.
    South,
    /// -X.
    West,
    /// +X.
    East,
}

impl Direction {
    /// The direction named as in a block state.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "down" => Self::Down,
            "up" => Self::Up,
            "north" => Self::North,
            "south" => Self::South,
            "west" => Self::West,
            "east" => Self::East,
            _ => return None,
        })
    }

    /// The name in a block state.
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

    /// The unit step.
    #[must_use]
    pub fn step(self) -> Pos {
        match self {
            Self::Down => [0, -1, 0],
            Self::Up => [0, 1, 0],
            Self::North => [0, 0, -1],
            Self::South => [0, 0, 1],
            Self::West => [-1, 0, 0],
            Self::East => [1, 0, 0],
        }
    }

    /// The opposite direction.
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

    /// Whether the direction is along X or Z.
    #[must_use]
    pub fn is_horizontal(self) -> bool {
        !matches!(self, Self::Down | Self::Up)
    }

    fn clockwise(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
            v => v,
        }
    }
}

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
