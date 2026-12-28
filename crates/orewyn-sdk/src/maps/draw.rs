//! Text and pictures on a [`MapCanvas`].

use super::{MapCanvas, font};
use crate::text::Rgb;

/// From the west edge of a character to the west edge of the next one.
const ADVANCE: i32 = 6;
/// From the north edge of a line of text to the north edge of the next one.
const LINE: i32 = 9;

impl MapCanvas {
    /// Writes a text in one color. `x`, `y` is the north west pixel of the first character.
    ///
    /// Each character is 5 pixels wide and the next one starts 6 pixels to the east. A newline
    /// starts a line 9 pixels to the south. The font has the printable ASCII characters, and
    /// shows every other character as `?`. The pixels around the characters do not change.
    pub fn text(&mut self, x: i32, y: i32, text: &str, color: u8) {
        let mut top = y;
        for line in text.split('\n') {
            let mut left = x;
            for character in line.chars() {
                self.character(left, top, character, color);
                left = left.saturating_add(ADVANCE);
            }
            top = top.saturating_add(LINE);
        }
    }

    fn character(&mut self, x: i32, y: i32, character: char, color: u8) {
        let Some(glyph) = font::glyph(character) else {
            return;
        };
        for (down, bits) in (0..).zip(glyph) {
            for across in 0..font::WIDTH {
                if bits & (1 << (font::WIDTH - 1 - across)) != 0 {
                    let x = x.saturating_add(i32::from(across));
                    self.set(x, y.saturating_add(down), color);
                }
            }
        }
    }

    /// Draws a picture of `width` pixels across, with its north west pixel at `x`, `y`.
    ///
    /// `rgba` holds 4 bytes for each pixel (red, green, blue and alpha), row by row from north
    /// to south. Each pixel gets the [`MapCanvas::nearest_color`] of its color. A pixel with an
    /// alpha below 128 does not change the canvas. A `width` of 0 draws nothing, and so do
    /// bytes after the last whole pixel.
    pub fn image(&mut self, x: i32, y: i32, width: u32, rgba: &[u8]) {
        let Ok(width) = usize::try_from(width) else {
            return;
        };
        if width == 0 {
            return;
        }
        // Pictures have areas of one color, so the last match saves most searches.
        let mut last: Option<(Rgb, u8)> = None;
        let pixels = rgba.as_chunks::<4>().0;
        for (at, &[red, green, blue, alpha]) in pixels.iter().enumerate() {
            let (Ok(across), Ok(down)) = (i32::try_from(at % width), i32::try_from(at / width))
            else {
                return;
            };
            let (x, y) = (x.saturating_add(across), y.saturating_add(down));
            if alpha < 128 || self.get(x, y).is_none() {
                continue;
            }
            let color = Rgb(red, green, blue);
            let byte = match last {
                Some((before, byte)) if before == color => byte,
                _ => Self::nearest_color(color),
            };
            last = Some((color, byte));
            self.set(x, y, byte);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_puts_pixels_and_a_newline_starts_a_line() {
        let mut canvas = MapCanvas::new(1, 1).unwrap();
        canvas.text(0, 0, "|\n|", 4);
        let drawn = canvas
            .tile(0, 0)
            .iter()
            .filter(|&&pixel| pixel != 0)
            .count();
        assert_eq!(drawn, 14);
        assert_eq!(canvas.get(2, 0), Some(4));
        assert_eq!(canvas.get(2, LINE), Some(4));
    }

    #[test]
    fn a_pixel_of_a_picture_with_low_alpha_is_skipped() {
        let mut canvas = MapCanvas::new(1, 1).unwrap();
        canvas.image(0, 0, 1, &[255, 255, 255, 127, 255, 255, 255, 128, 9]);
        assert_eq!(canvas.get(0, 0), Some(0));
        assert_eq!(canvas.get(0, 1), Some(34));
    }
}
