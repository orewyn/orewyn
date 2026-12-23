//! The text form of a font: one glyph a line.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::fmt;

use super::{Font, Glyph, MAX_GLYPH_SIZE, MAX_GLYPHS, Source};

/// Why a font did not parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontError {
    /// The line at fault, from 1; 0 when the fault is in no one line.
    pub line: usize,
    /// What is wrong with it.
    pub problem: Problem,
}

/// What is wrong with a font.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Problem {
    /// The line is not a character, a space and the rows.
    Syntax,
    /// A row has a character other than `#` and `.`.
    Pixel,
    /// The rows of the glyph differ in width.
    Ragged,
    /// The glyph has no width, or is over [`MAX_GLYPH_SIZE`] either way.
    Size,
    /// The glyph does not have as many rows as the first one.
    Height,
    /// An earlier line drew the same character.
    Duplicate,
    /// The font has more than [`MAX_GLYPHS`] glyphs.
    TooMany,
    /// The font has no glyph.
    Empty,
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.problem {
            Problem::Syntax => "not a character, a space and rows split by /",
            Problem::Pixel => "a row holds something other than # and .",
            Problem::Ragged => "the rows differ in width",
            Problem::Size => "a glyph is empty or over 32 pixels",
            Problem::Height => "a glyph differs in height from the first",
            Problem::Duplicate => "the character is drawn twice",
            Problem::TooMany => "more than 1024 glyphs",
            Problem::Empty => "the font has no glyph",
        };
        write!(f, "font line {}: {what}", self.line)
    }
}

impl core::error::Error for FontError {}

impl Font {
    /// Reads a font from its text form, one glyph a line: the character, a
    /// space, then its rows from the top, split by `/`, with `#` for a block
    /// and `.` for none. Lines that are empty or start with `//` are skipped.
    ///
    /// Every glyph has the same number of rows; each has its own width.
    /// A character the font lacks draws as its capital, else as `?`, else
    /// as nothing.
    ///
    /// ```
    /// use orewyn_kit::blocktext::{Font, Spacing};
    ///
    /// let font = Font::parse("o ###/#.#/###\nx #.#/.#./#.#")?;
    /// assert_eq!(font.height(), 3);
    /// assert_eq!(font.width("xo", Spacing::Proportional), Ok(7));
    /// # Ok::<(), orewyn_kit::blocktext::FontError>(())
    /// ```
    ///
    /// # Errors
    /// [`FontError`] with the line and the [`Problem`].
    pub fn parse(source: &str) -> Result<Self, FontError> {
        let mut glyphs = BTreeMap::new();
        let (mut height, mut widest) = (0, 0);
        for (number, line) in source.lines().enumerate() {
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            let fail = |problem| FontError {
                line: number + 1,
                problem,
            };
            let (c, glyph) = glyph(line).map_err(fail)?;
            let rows = u32::try_from(glyph.rows.len()).unwrap_or(u32::MAX);
            if glyphs.is_empty() {
                height = rows;
            }
            if rows > MAX_GLYPH_SIZE {
                return Err(fail(Problem::Size));
            }
            if rows != height {
                return Err(fail(Problem::Height));
            }
            widest = widest.max(glyph.width);
            if glyphs.insert(c, glyph).is_some() {
                return Err(fail(Problem::Duplicate));
            }
            if glyphs.len() > MAX_GLYPHS {
                return Err(fail(Problem::TooMany));
            }
        }
        if glyphs.is_empty() {
            return Err(FontError {
                line: 0,
                problem: Problem::Empty,
            });
        }
        Ok(Self {
            source: Source::Table {
                height,
                widest,
                glyphs,
            },
        })
    }
}

fn glyph(line: &str) -> Result<(char, Glyph), Problem> {
    let mut chars = line.chars();
    let c = chars.next().ok_or(Problem::Syntax)?;
    let art = chars.as_str().strip_prefix(' ').ok_or(Problem::Syntax)?;
    let mut width = None;
    let mut rows = Vec::new();
    for row in art.trim_end().split('/') {
        let (mask, columns) = mask(row)?;
        if *width.get_or_insert(columns) != columns {
            return Err(Problem::Ragged);
        }
        rows.push(mask);
    }
    match width {
        Some(width) if width > 0 => Ok((c, Glyph { width, rows })),
        _ => Err(Problem::Size),
    }
}

/// One row as a bit mask, and its width.
fn mask(row: &str) -> Result<(u32, u32), Problem> {
    let mut out = (0, 0);
    for pixel in row.chars() {
        if out.1 == MAX_GLYPH_SIZE {
            return Err(Problem::Size);
        }
        match pixel {
            '#' => out.0 |= 1 << out.1,
            '.' => {}
            _ => return Err(Problem::Pixel),
        }
        out.1 += 1;
    }
    Ok(out)
}
