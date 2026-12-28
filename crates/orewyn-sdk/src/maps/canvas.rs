//! A picture across several maps, drawn by the plugin itself.

use alloc::vec;
use alloc::vec::Vec;

use super::palette;
use crate::error::Error;
use crate::text::Rgb;

/// The pixels of one side of a map.
const SIDE: usize = 128;
/// The most maps of one side of a canvas.
const MOST: u32 = 16;

/// A picture across `columns` by `rows` maps of 128 by 128 pixels. Draw on it, then send each
/// [`MapCanvas::tile`] to its map.
///
/// A pixel is a color byte of vanilla maps: the number of a base color times 4, plus a shade.
/// The byte 0 is transparent, and a new canvas is transparent. `x` goes east and `y` goes south
/// from the north west corner. All drawing outside the canvas is cut off.
///
/// ```
/// use orewyn::maps::MapCanvas;
/// use orewyn::prelude::*;
/// use orewyn::text::Rgb;
///
/// fn sign() -> Result<Vec<u8>, Error> {
///     let mut canvas = MapCanvas::new(2, 1)?;
///     canvas.fill(0, 0, 256, 128, MapCanvas::nearest_color(Rgb(255, 255, 255)));
///     canvas.text(8, 8, "Spawn\nWelcome!", MapCanvas::nearest_color(Rgb(0, 0, 0)));
///     Ok(canvas.tile(1, 0))
/// }
/// # assert_eq!(sign().map(|tile| tile.len()), Ok(16384));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapCanvas {
    columns: u32,
    rows: u32,
    /// The pixels across the whole canvas.
    width: usize,
    /// Row by row from north to south.
    pixels: Vec<u8>,
}

impl MapCanvas {
    /// A transparent canvas of `columns` by `rows` maps.
    ///
    /// # Errors
    ///
    /// When `columns` or `rows` is 0 or over 16.
    pub fn new(columns: u32, rows: u32) -> Result<Self, Error> {
        let fits = |maps: u32| (1..=MOST).contains(&maps);
        if !fits(columns) || !fits(rows) {
            return Err(Error::new(alloc::format!(
                "a canvas of {columns} by {rows} maps is not 1 to {MOST} maps on each side"
            )));
        }
        let pixels = |maps: u32| usize::try_from(maps).map_or(0, |maps| maps * SIDE);
        let width = pixels(columns);
        Ok(Self {
            columns,
            rows,
            width,
            pixels: vec![0; width * pixels(rows)],
        })
    }

    /// The color byte that looks most like a color. It never gives the transparent byte 0.
    #[must_use]
    pub fn nearest_color(color: Rgb) -> u8 {
        palette::nearest(color)
    }

    /// The maps from west to east.
    #[must_use]
    pub fn columns(&self) -> u32 {
        self.columns
    }

    /// The maps from north to south.
    #[must_use]
    pub fn rows(&self) -> u32 {
        self.rows
    }

    /// The color byte of a pixel. `None` means that the pixel is outside the canvas.
    #[must_use]
    pub fn get(&self, x: i32, y: i32) -> Option<u8> {
        self.pixels.get(self.index(x, y)?).copied()
    }

    /// Sets the color byte of a pixel.
    pub fn set(&mut self, x: i32, y: i32, color: u8) {
        let index = self.index(x, y);
        if let Some(pixel) = index.and_then(|index| self.pixels.get_mut(index)) {
            *pixel = color;
        }
    }

    /// Fills a rectangle of `width` by `height` pixels. `x`, `y` is its north west pixel.
    pub fn fill(&mut self, x: i32, y: i32, width: u32, height: u32, color: u8) {
        // The part of one side that is on the canvas, as its first pixel and the one after it.
        let cut = |start: i32, length: u32, most: usize| {
            let end = i64::from(start) + i64::from(length);
            let on = |at: i64| usize::try_from(at.max(0)).map_or(most, |at| at.min(most));
            on(i64::from(start))..on(end)
        };
        let across = cut(x, width, self.width);
        let down = cut(y, height, self.pixels.len() / self.width);
        for row in self
            .pixels
            .chunks_exact_mut(self.width)
            .take(down.end)
            .skip(down.start)
        {
            if let Some(part) = row.get_mut(across.clone()) {
                part.fill(color);
            }
        }
    }

    /// The 16384 color bytes of one map, row by row from north to south. `column` 0 is the
    /// west map and `row` 0 is the north map. A map outside the canvas is transparent.
    #[must_use]
    pub fn tile(&self, column: u32, row: u32) -> Vec<u8> {
        let mut tile = vec![0; SIDE * SIDE];
        if column >= self.columns || row >= self.rows {
            return tile;
        }
        let (Ok(column), Ok(row)) = (usize::try_from(column), usize::try_from(row)) else {
            return tile;
        };
        let lines = self.pixels.chunks_exact(self.width).skip(row * SIDE);
        for (to, from) in tile.as_chunks_mut::<SIDE>().0.iter_mut().zip(lines) {
            if let Some(part) = from.get(column * SIDE..(column + 1) * SIDE) {
                to.copy_from_slice(part);
            }
        }
        tile
    }

    /// Where a pixel is in `pixels`, when it is on the canvas.
    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let x = usize::try_from(x).ok().filter(|&x| x < self.width)?;
        let y = usize::try_from(y).ok()?;
        let index = y.checked_mul(self.width)?.checked_add(x)?;
        (index < self.pixels.len()).then_some(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas(columns: u32, rows: u32) -> MapCanvas {
        MapCanvas::new(columns, rows).unwrap()
    }

    fn drawn(canvas: &MapCanvas) -> usize {
        canvas.pixels.iter().filter(|&&pixel| pixel != 0).count()
    }

    #[test]
    fn a_size_of_no_map_or_over_16_maps_is_refused() {
        for (columns, rows) in [(0, 1), (1, 0), (17, 1), (1, 17)] {
            assert!(MapCanvas::new(columns, rows).is_err());
        }
        assert!(MapCanvas::new(16, 16).is_ok());
    }

    #[test]
    fn drawing_outside_is_cut_off() {
        let mut canvas = canvas(1, 1);
        canvas.set(-1, 0, 4);
        canvas.set(128, 0, 4);
        canvas.set(0, 128, 4);
        canvas.text(i32::MAX, i32::MAX, "a\nb", 4);
        canvas.image(i32::MAX, i32::MIN, 2, &[255; 16]);
        assert_eq!(drawn(&canvas), 0);
        assert_eq!(canvas.get(-1, 0), None);
        canvas.fill(-5, 126, 7, u32::MAX, 4);
        assert_eq!(drawn(&canvas), 4);
        assert_eq!(canvas.get(1, 127), Some(4));
    }

    #[test]
    fn tiles_split_a_rectangle_at_the_seam() {
        let mut canvas = canvas(2, 2);
        canvas.fill(127, 127, 2, 2, 8);
        for (column, row, at) in [(0, 0, 16383), (1, 0, 16256), (0, 1, 127), (1, 1, 0)] {
            let tile = canvas.tile(column, row);
            assert_eq!(tile.iter().position(|&pixel| pixel == 8), Some(at));
            assert_eq!(tile.iter().rposition(|&pixel| pixel == 8), Some(at));
        }
        assert_eq!(canvas.tile(2, 0), vec![0; 16384]);
    }

    #[test]
    fn the_nearest_color_of_a_map_color_is_that_color() {
        // Base color 1 (grass) and base color 8 (snow) at full shade.
        assert_eq!(MapCanvas::nearest_color(Rgb(127, 178, 56)), 6);
        assert_eq!(MapCanvas::nearest_color(Rgb(255, 255, 255)), 34);
        // Black has no exact match. Color 29 at its darkest shade is the nearest.
        assert_eq!(MapCanvas::nearest_color(Rgb(0, 0, 0)), 119);
    }
}
