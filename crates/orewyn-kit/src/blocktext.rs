//! Text to blocks: a string drawn with a bitmap font, as block positions on
//! a wall or a floor.
//!
//! Five [`Font`]s come with the kit, and [`Font::parse`] reads your own.
//!
//! ```
//! use orewyn_kit::blocktext::{Font, Spacing};
//! use orewyn_kit::geom::{BlockPos, Facing};
//!
//! let at = BlockPos::new(0, 80, 0);
//! let sign = Font::serif().render("Hi", at, Facing::South, 1, Spacing::Proportional)?;
//! assert!(sign.iter().all(|p| p.z == 0 && p.y <= 80));
//! # Ok::<(), orewyn_kit::shapes::TooLarge>(())
//! ```

use alloc::vec::Vec;

use crate::geom::{BlockPos, Facing};
use crate::shapes::{MAX_BLOCKS, TooLarge};

mod font;

use font::Bits;
pub use font::{Font, FontError, MAX_GLYPH_SIZE, MAX_GLYPHS, Problem};

/// The most characters one call draws.
pub const MAX_CHARS: usize = 256;

/// The largest scale: one pixel as a square of this many blocks a side.
pub const MAX_SCALE: u32 = 16;

/// How wide each character is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spacing {
    /// Every character takes the width of the font's widest: 8 pixels in
    /// [`Font::classic`], the widest glyph and one empty column elsewhere.
    Fixed,
    /// Each character is as wide as its pixels, with one empty column
    /// between characters.
    Proportional,
}

/// A character in a line: its first column in the line, its glyph, the
/// first column of the glyph that is drawn, and how many columns are drawn.
struct Placed<'a> {
    x: u32,
    bits: Bits<'a>,
    first: u32,
    width: u32,
}

impl Font {
    /// The lit pixels of `text` as `(column, row)`, row 0 at the top, in
    /// reading order: row by row, left to right.
    ///
    /// # Errors
    /// [`TooLarge`] when `text` has more than [`MAX_CHARS`] characters.
    pub fn pixels(&self, text: &str, spacing: Spacing) -> Result<Vec<(u32, u32)>, TooLarge> {
        let line = self.layout(text, spacing)?;
        let mut out = Vec::new();
        for row in 0..self.height() {
            for glyph in &line {
                let bits = glyph.bits.row(row);
                out.extend(
                    (0..glyph.width)
                        .filter(|c| bits >> (glyph.first + c) & 1 == 1)
                        .map(|c| (glyph.x + c, row)),
                );
            }
        }
        Ok(out)
    }

    /// The width of `text` in pixels.
    ///
    /// # Errors
    /// [`TooLarge`] when `text` has more than [`MAX_CHARS`] characters.
    pub fn width(&self, text: &str, spacing: Spacing) -> Result<u32, TooLarge> {
        let line = self.layout(text, spacing)?;
        Ok(line.last().map_or(0, |g| g.x + g.width))
    }

    /// The blocks of `text` drawn from `top_left`, the block a viewer sees
    /// at the text's top left. `facing` is the side the text is read from:
    /// on a wall (`North`, `South`, `East`, `West`) the text runs down; on a
    /// floor or a ceiling (`Up`, `Down`) its top is to the north and it runs
    /// to the east. Each pixel is a `scale` by `scale` square. The blocks
    /// come in reading order.
    ///
    /// # Errors
    /// [`TooLarge`] when `text` has more than [`MAX_CHARS`] characters, the
    /// scale is 0 or over [`MAX_SCALE`], or the text needs more than
    /// [`MAX_BLOCKS`] blocks.
    pub fn render(
        &self,
        text: &str,
        top_left: BlockPos,
        facing: Facing,
        scale: u32,
        spacing: Spacing,
    ) -> Result<Vec<BlockPos>, TooLarge> {
        let px = self.pixels(text, spacing)?;
        let blocks = u64::try_from(px.len())
            .unwrap_or(u64::MAX)
            .saturating_mul(u64::from(scale) * u64::from(scale));
        if scale == 0 || scale > MAX_SCALE || blocks > MAX_BLOCKS as u64 {
            return Err(TooLarge { volume: blocks });
        }
        let (right, down) = axes(facing);
        let at = |along: u32, below: u32| {
            // along and below are under 256 * 33 * 16, far inside i32.
            let (a, b) = (
                i32::try_from(along).unwrap_or(0),
                i32::try_from(below).unwrap_or(0),
            );
            top_left.offset(
                right.0 * a + down.0 * b,
                right.1 * a + down.1 * b,
                right.2 * a + down.2 * b,
            )
        };
        let mut out = Vec::with_capacity(px.len());
        for (col, row) in px {
            for dy in 0..scale {
                for dx in 0..scale {
                    out.push(at(col * scale + dx, row * scale + dy));
                }
            }
        }
        Ok(out)
    }

    fn layout(&self, text: &str, spacing: Spacing) -> Result<Vec<Placed<'_>>, TooLarge> {
        let count = text.chars().count();
        if count > MAX_CHARS {
            return Err(TooLarge {
                volume: u64::try_from(count).unwrap_or(u64::MAX),
            });
        }
        let (cell, gap) = self.cell();
        let mut out = Vec::with_capacity(count);
        let mut x = 0;
        for c in text.chars() {
            let bits = self.glyph(c);
            let (first, width, gap) = match spacing {
                Spacing::Fixed => (0, cell, gap),
                Spacing::Proportional => {
                    let (first, width) = bits.lit_columns(self.height());
                    (first, width, 1)
                }
            };
            out.push(Placed {
                x,
                bits,
                first,
                width,
            });
            x += width + gap;
        }
        Ok(out)
    }
}

/// The step to the reader's right and the step down the text.
const fn axes(facing: Facing) -> ((i32, i32, i32), (i32, i32, i32)) {
    match facing {
        Facing::South => ((1, 0, 0), (0, -1, 0)),
        Facing::North => ((-1, 0, 0), (0, -1, 0)),
        Facing::East => ((0, 0, -1), (0, -1, 0)),
        Facing::West => ((0, 0, 1), (0, -1, 0)),
        Facing::Up | Facing::Down => ((1, 0, 0), (0, 0, 1)),
    }
}

#[cfg(test)]
mod tests;
