//! Cells and the steps between them.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;

use super::{Area, CHUNK, Cell, IN_SECTION, LEVEL, NONE, X, Z};

impl Area<'_> {
    /// The lowest height that has light.
    pub fn floor(&self) -> i32 {
        self.dimension.min_y - 16
    }

    /// The height above the highest one that has light.
    pub fn ceiling(&self) -> i32 {
        self.dimension.min_y + self.dimension.height + 16
    }

    /// The cell at [`Area::floor`] in the column of a position, if its chunk is in the area.
    pub fn column(&self, x: i32, z: i32) -> Option<Cell> {
        let chunk = self.find(ChunkPos::of_block(x, z))?;
        let local = |v: i32| usize::try_from(v & 15).unwrap_or(0);
        Some(chunk << CHUNK | local(z) << 4 | local(x))
    }

    /// The cell at height `y` of a column; `None` where there is no light.
    pub fn up(&self, column: Cell, y: i32) -> Option<Cell> {
        if y >= self.ceiling() {
            return None;
        }
        let up = usize::try_from(y.checked_sub(self.floor())?).ok()?;
        Some(column + up * LEVEL)
    }

    /// The cell of a position, if it is in a chunk of the area, at a height that has light.
    pub fn cell(&self, [x, y, z]: Pos) -> Option<Cell> {
        self.up(self.column(x, z)?, y)
    }

    /// The cell one step away in direction `dir` of the light report (down, up, north, south,
    /// west, east); `None` outside the area.
    #[expect(
        clippy::inline_always,
        reason = "every step of an update goes through here"
    )]
    #[inline(always)]
    pub fn near(&self, cell: Cell, dir: usize) -> Option<Cell> {
        let up = (cell >> 8) & IN_SECTION;
        match dir {
            0 => (up > 0).then(|| cell - LEVEL),
            1 => (up + 1 < self.layers * 16).then_some(cell + LEVEL),
            2 if cell & Z == 0 => self.over(cell, 0).map(|c| c | Z),
            2 => Some(cell - 16),
            3 if cell & Z == Z => self.over(cell, 1).map(|c| c & !Z),
            3 => Some(cell + 16),
            4 if cell & X == 0 => self.over(cell, 2).map(|c| c | X),
            4 => Some(cell - 1),
            _ if cell & X == X => self.over(cell, 3).map(|c| c & !X),
            _ => Some(cell + 1),
        }
    }

    /// The same cell in the chunk beside, on side `side` of [`Part::beside`].
    fn over(&self, cell: Cell, side: usize) -> Option<Cell> {
        let chunk = self.part(cell >> CHUNK).beside[side];
        (chunk != NONE).then_some(chunk << CHUNK | (cell & ((1 << CHUNK) - 1)))
    }
}
