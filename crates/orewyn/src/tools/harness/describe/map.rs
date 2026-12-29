//! A filled map that a client was sent, as one line, and the picture that lines make.

use std::fmt::Write as _;

use crate::tools::testclient::protocol::generated::play::clientbound::MapItemData;
use crate::tools::testclient::protocol::generated::types::MapColorPatch;

/// The pixels of a side of a map.
const SIDE: usize = 128;

/// The number of the map, then the pixels that came with it. They are their west and north
/// edge, width and height, and their colours in hexadecimal.
pub(super) fn data(sent: &MapItemData) -> String {
    let mut line = sent.map_id.0.to_string();
    if let MapColorPatch::Patch {
        width,
        height,
        start_x,
        start_y,
        colors,
    } = &sent.colors
    {
        // Writing to a `String` cannot fail.
        let _ = write!(line, " {start_x},{start_y},{width},{height} ");
        for color in colors.iter() {
            let _ = write!(line, "{color:02x}");
        }
    }
    line
}

/// Draws the pixels of one line of [`data`] into the picture of the map `id`, row by row
/// from north to south. A line of another map changes nothing.
pub(in crate::tools::harness) fn apply(picture: &mut [u8], id: i32, line: &str) -> Option<()> {
    let mut words = line.split(' ');
    if words.next()?.parse() != Ok(id) {
        return None;
    }
    let mut edges = words.next()?.split(',').map(|e| e.parse::<usize>().ok());
    let (x, z, width) = (edges.next()??, edges.next()??, edges.next()??);
    let hex = words.next()?.as_bytes();
    for (at, pair) in hex.chunks(2).enumerate() {
        let color = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
        let pixel = (z + at / width.max(1)) * SIDE + x + at % width.max(1);
        *picture.get_mut(pixel)? = color;
    }
    Some(())
}

/// A map that nothing was drawn on.
pub(in crate::tools::harness) fn blank() -> Vec<u8> {
    vec![0; SIDE * SIDE]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_draws_its_rectangle_into_the_picture_of_its_map() {
        let mut picture = blank();
        apply(&mut picture, 3, "3 1,2,2,2 0a0b0c0d");
        apply(&mut picture, 3, "4 0,0,1,1 ff");
        assert_eq!(picture[2 * SIDE + 1..2 * SIDE + 3], [10, 11]);
        assert_eq!(picture[3 * SIDE + 1..3 * SIDE + 3], [12, 13]);
        assert_eq!(picture[0], 0);
    }
}
