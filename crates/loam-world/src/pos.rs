//! Positions and the height of a dimension.

/// A chunk column: block `x >> 4`, `z >> 4`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ChunkPos {
    /// Chunk x.
    pub x: i32,
    /// Chunk z.
    pub z: i32,
}

impl ChunkPos {
    /// The chunk that holds a block position.
    #[must_use]
    pub fn of_block(x: i32, z: i32) -> Self {
        Self {
            x: x >> 4,
            z: z >> 4,
        }
    }
}

/// A block position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct BlockPos {
    /// Block x.
    pub x: i32,
    /// Block y.
    pub y: i32,
    /// Block z.
    pub z: i32,
}

/// The vertical extent of a dimension: the lowest block and the height, both multiples of 16.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dimension {
    /// The lowest block y.
    pub min_y: i32,
    /// The number of blocks from the lowest to the highest.
    pub height: i32,
}

impl Dimension {
    /// The overworld: from -64, 384 blocks high.
    pub const OVERWORLD: Self = Self {
        min_y: -64,
        height: 384,
    };

    /// The number of chunk sections.
    #[must_use]
    pub fn sections(self) -> usize {
        usize::try_from(self.height / 16).unwrap_or(0)
    }

    /// Whether the extent is a whole number of chunk sections, at least one, and not huge.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.height > 0 && self.height <= 4096 && self.height % 16 == 0 && self.min_y % 16 == 0
    }
}
