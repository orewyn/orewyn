//! Text to blocks: a string drawn with an 8×8 bitmap font, as block
//! positions on a wall or a floor.
//!
//! The font is [font8x8](https://crates.io/crates/font8x8) (MIT): basic
//! Latin and Latin-1. Other characters are drawn as `?`.
//!
//! ```
//! use orewyn_kit::blocktext::{self, Spacing};
//! use orewyn_kit::geom::{BlockPos, Facing};
//!
//! let sign = blocktext::render("HI", BlockPos::new(0, 80, 0), Facing::South, 1, Spacing::Proportional)?;
//! assert!(sign.iter().all(|p| p.z == 0 && p.y <= 80));
//! # Ok::<(), orewyn_kit::shapes::TooLarge>(())
//! ```

use alloc::vec::Vec;

use font8x8::legacy::{BASIC_LEGACY, LATIN_LEGACY};

use crate::geom::{BlockPos, Facing};
use crate::shapes::{MAX_BLOCKS, TooLarge};

/// The height of a line of text, in pixels.
pub const HEIGHT: u32 = 8;

/// The most characters one call draws.
pub const MAX_CHARS: usize = 256;

/// The largest scale: one pixel as a square of this many blocks a side.
pub const MAX_SCALE: u32 = 16;

/// How wide each character is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spacing {
    /// Every character is 8 pixels wide.
    Fixed,
    /// Each character is as wide as its pixels, with one empty column
    /// between characters; a space is 3 pixels.
    Proportional,
}

/// The lit pixels of `text` as `(column, row)`, row 0 at the top, in
/// reading order: row by row, left to right.
///
/// # Errors
/// [`TooLarge`] when `text` has more than [`MAX_CHARS`] characters.
pub fn pixels(text: &str, spacing: Spacing) -> Result<Vec<(u32, u32)>, TooLarge> {
    let glyphs = layout(text, spacing)?;
    let mut out = Vec::new();
    for row in 0..HEIGHT {
        for (x, glyph, first, width) in &glyphs {
            let bits = glyph[row as usize];
            out.extend(
                (*first..*first + *width)
                    .filter(|c| bits >> c & 1 == 1)
                    .map(|c| (x + c - first, row)),
            );
        }
    }
    Ok(out)
}

/// The width of `text` in pixels.
///
/// # Errors
/// [`TooLarge`] when `text` has more than [`MAX_CHARS`] characters.
pub fn width(text: &str, spacing: Spacing) -> Result<u32, TooLarge> {
    let glyphs = layout(text, spacing)?;
    Ok(glyphs.last().map_or(0, |(x, _, _, w)| x + w))
}

/// The blocks of `text` drawn from `top_left`, the block a viewer sees at
/// the text's top left. `facing` is the side the text is read from: on a
/// wall (`North`, `South`, `East`, `West`) the text runs down; on a floor
/// or a ceiling (`Up`, `Down`) its top is to the north and it runs to the
/// east. Each pixel is a `scale` by `scale` square. The blocks come in
/// reading order.
///
/// # Errors
/// [`TooLarge`] when `text` has more than [`MAX_CHARS`] characters, the
/// scale is 0 or over [`MAX_SCALE`], or the text needs more than
/// [`MAX_BLOCKS`] blocks.
pub fn render(
    text: &str,
    top_left: BlockPos,
    facing: Facing,
    scale: u32,
    spacing: Spacing,
) -> Result<Vec<BlockPos>, TooLarge> {
    let px = pixels(text, spacing)?;
    let blocks = u64::try_from(px.len())
        .unwrap_or(u64::MAX)
        .saturating_mul(u64::from(scale) * u64::from(scale));
    if scale == 0 || scale > MAX_SCALE || blocks > MAX_BLOCKS as u64 {
        return Err(TooLarge { volume: blocks });
    }
    let (right, down) = axes(facing);
    let at = |along: u32, below: u32| {
        // along and below are under 256 * 9 * 16, far inside i32.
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

/// A character in a line: its first column in the line, its glyph, the
/// first column of the glyph that is drawn, and how many columns are drawn.
type Placed = (u32, [u8; 8], u32, u32);

fn layout(text: &str, spacing: Spacing) -> Result<Vec<Placed>, TooLarge> {
    let count = text.chars().count();
    if count > MAX_CHARS {
        return Err(TooLarge {
            volume: u64::try_from(count).unwrap_or(u64::MAX),
        });
    }
    let mut out = Vec::with_capacity(count);
    let mut x = 0;
    for c in text.chars() {
        let glyph = glyph(c);
        let (first, w) = match spacing {
            Spacing::Fixed => (0, 8),
            Spacing::Proportional => columns(glyph),
        };
        out.push((x, glyph, first, w));
        x += w + u32::from(spacing == Spacing::Proportional);
    }
    Ok(out)
}

/// The first lit column and the number of columns to the last lit one;
/// an empty glyph is 3 columns wide.
fn columns(glyph: [u8; 8]) -> (u32, u32) {
    let lit = glyph.iter().fold(0u8, |acc, r| acc | r);
    if lit == 0 {
        return (0, 3);
    }
    let first = lit.trailing_zeros();
    let last = lit.ilog2();
    (first, last - first + 1)
}

fn glyph(c: char) -> [u8; 8] {
    let code = u32::from(c);
    let found = match code {
        0x20..=0x7E => usize::try_from(code).ok().and_then(|i| BASIC_LEGACY.get(i)),
        0xA0..=0xFF => usize::try_from(code - 0xA0)
            .ok()
            .and_then(|i| LATIN_LEGACY.get(i)),
        _ => None,
    };
    found
        .copied()
        .unwrap_or_else(|| BASIC_LEGACY[usize::from(b'?')])
}

#[cfg(test)]
mod tests;
