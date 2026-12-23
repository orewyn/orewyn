//! The fonts: the five that come with the kit, and how a character finds
//! its glyph.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use font8x8::legacy::{BASIC_LEGACY, LATIN_LEGACY};

mod parse;

pub use parse::{FontError, Problem};

/// The largest glyph, in pixels, in either direction.
pub const MAX_GLYPH_SIZE: u32 = 32;

/// The most glyphs a parsed font holds.
pub const MAX_GLYPHS: usize = 1024;

/// A bitmap font to draw block text in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Font {
    source: Source,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Source {
    /// The 8×8 glyphs of `font8x8`, read from its tables without a copy.
    Classic,
    /// A parsed font: the height of a line, the widest glyph, and the glyphs.
    Table {
        height: u32,
        widest: u32,
        glyphs: BTreeMap<char, Glyph>,
    },
}

/// A parsed glyph: its width, and one bit mask a row with bit 0 on the left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Glyph {
    width: u32,
    rows: Vec<u32>,
}

/// The pixels of one character, borrowed from its font.
#[derive(Debug, Clone, Copy)]
pub(super) enum Bits<'a> {
    Classic([u8; 8]),
    Table(&'a Glyph),
    Blank(u32),
}

impl Bits<'_> {
    pub(super) fn row(&self, row: u32) -> u32 {
        let row = usize::try_from(row).unwrap_or(usize::MAX);
        match self {
            Self::Classic(rows) => rows.get(row).copied().map_or(0, u32::from),
            Self::Table(glyph) => glyph.rows.get(row).copied().unwrap_or(0),
            Self::Blank(_) => 0,
        }
    }

    /// The first lit column and the number of columns to the last lit one.
    /// A glyph with no lit pixel is a space: 3 columns in the classic font,
    /// its own width in a parsed one.
    pub(super) fn lit_columns(&self, height: u32) -> (u32, u32) {
        let lit = (0..height).fold(0, |acc, row| acc | self.row(row));
        if lit == 0 {
            let width = match self {
                Self::Classic(_) => 3,
                Self::Table(glyph) => glyph.width,
                Self::Blank(width) => *width,
            };
            return (0, width);
        }
        let first = lit.trailing_zeros();
        (first, lit.ilog2() - first + 1)
    }
}

impl Font {
    /// The 8×8 font of [font8x8](https://crates.io/crates/font8x8) (MIT):
    /// heavy, with basic Latin and Latin-1.
    #[must_use]
    pub const fn classic() -> Self {
        Self {
            source: Source::Classic,
        }
    }

    /// 3×5, capitals only, for small signs. Lowercase draws as capitals.
    #[must_use]
    pub fn tiny() -> Self {
        Self::built_in(include_str!("../../fonts/tiny.font"))
    }

    /// A thin 5×7 pixel font with two rows for descenders.
    #[must_use]
    pub fn pixel() -> Self {
        Self::built_in(include_str!("../../fonts/pixel.font"))
    }

    /// A 7-row font with serifs and two rows for descenders.
    #[must_use]
    pub fn serif() -> Self {
        Self::built_in(include_str!("../../fonts/serif.font"))
    }

    /// 10 rows with strokes two pixels thick, capitals only, for big titles.
    /// Lowercase draws as capitals.
    #[must_use]
    pub fn banner() -> Self {
        Self::built_in(include_str!("../../fonts/banner.font"))
    }

    /// A font from the crate. The tests parse each one, so the fallback is
    /// never taken.
    fn built_in(source: &str) -> Self {
        Self::parse(source).unwrap_or_else(|_| Self::classic())
    }

    /// The height of a line of text, in pixels, descenders included.
    #[must_use]
    pub const fn height(&self) -> u32 {
        match &self.source {
            Source::Classic => 8,
            Source::Table { height, .. } => *height,
        }
    }

    /// The width of a character cell and the empty columns after it, under
    /// fixed spacing.
    pub(super) const fn cell(&self) -> (u32, u32) {
        match &self.source {
            Source::Classic => (8, 0),
            Source::Table { widest, .. } => (*widest, 1),
        }
    }

    /// The glyph of `c`; else of its capital; else of `?`; else nothing. A
    /// space that the font leaves out is half a cell of nothing.
    pub(super) fn glyph(&self, c: char) -> Bits<'_> {
        match &self.source {
            Source::Classic => Bits::Classic(classic(c)),
            Source::Table { widest, glyphs, .. } => {
                let mut upper = c.to_uppercase();
                let capital = upper.next().filter(|_| upper.next().is_none());
                let blank = Bits::Blank(widest.div_ceil(2));
                glyphs
                    .get(&c)
                    .or_else(|| capital.and_then(|u| glyphs.get(&u)))
                    .or_else(|| glyphs.get(&'?').filter(|_| c != ' '))
                    .map_or(blank, Bits::Table)
            }
        }
    }
}

fn classic(c: char) -> [u8; 8] {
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
