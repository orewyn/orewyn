//! The colors of vanilla maps, from the
//! [Map item format](https://minecraft.wiki/w/Map_item_format) page of the Minecraft wiki.
//!
//! A color byte is the number of a base color times 4, plus a shade. The bytes 0 to 3 are
//! transparent.

use crate::text::Rgb;

/// What each shade multiplies the channels of its base color by, in 255ths.
const SHADES: [u16; 4] = [180, 220, 255, 135];

/// The color byte that looks most like a color. It never gives a transparent byte. When two
/// bytes are equally near, the lower one wins.
pub(super) fn nearest(color: Rgb) -> u8 {
    let shaded = BASE
        .iter()
        .flat_map(|&base| SHADES.map(|by| shade(base, by)));
    // The first 4 bytes belong to the transparent base color.
    (4..=u8::MAX)
        .zip(shaded)
        .min_by_key(|&(_, other)| distance(color, other))
        .map_or(0, |(byte, _)| byte)
}

fn shade(Rgb(red, green, blue): Rgb, by: u16) -> Rgb {
    let channel = |value: u8| u8::try_from(u16::from(value) * by / 255).unwrap_or(u8::MAX);
    Rgb(channel(red), channel(green), channel(blue))
}

/// The square of the distance of two colors in RGB space.
fn distance(a: Rgb, b: Rgb) -> u32 {
    let square = |x: u8, y: u8| u32::from(x.abs_diff(y)).pow(2);
    square(a.0, b.0) + square(a.1, b.1) + square(a.2, b.2)
}

/// The base colors 1 to 61, in the order of their numbers.
const BASE: [Rgb; 61] = [
    Rgb(127, 178, 56),
    Rgb(247, 233, 163),
    Rgb(199, 199, 199),
    Rgb(255, 0, 0),
    Rgb(160, 160, 255),
    Rgb(167, 167, 167),
    Rgb(0, 124, 0),
    Rgb(255, 255, 255),
    Rgb(164, 168, 184),
    Rgb(151, 109, 77),
    Rgb(112, 112, 112),
    Rgb(64, 64, 255),
    Rgb(143, 119, 72),
    Rgb(255, 252, 245),
    Rgb(216, 127, 51),
    Rgb(178, 76, 216),
    Rgb(102, 153, 216),
    Rgb(229, 229, 51),
    Rgb(127, 204, 25),
    Rgb(242, 127, 165),
    Rgb(76, 76, 76),
    Rgb(153, 153, 153),
    Rgb(76, 127, 153),
    Rgb(127, 63, 178),
    Rgb(51, 76, 178),
    Rgb(102, 76, 51),
    Rgb(102, 127, 51),
    Rgb(153, 51, 51),
    Rgb(25, 25, 25),
    Rgb(250, 238, 77),
    Rgb(92, 219, 213),
    Rgb(74, 128, 255),
    Rgb(0, 217, 58),
    Rgb(129, 86, 49),
    Rgb(112, 2, 0),
    Rgb(209, 177, 161),
    Rgb(159, 82, 36),
    Rgb(149, 87, 108),
    Rgb(112, 108, 138),
    Rgb(186, 133, 36),
    Rgb(103, 117, 53),
    Rgb(160, 77, 78),
    Rgb(57, 41, 35),
    Rgb(135, 107, 98),
    Rgb(87, 92, 92),
    Rgb(122, 73, 88),
    Rgb(76, 62, 92),
    Rgb(76, 50, 35),
    Rgb(76, 82, 42),
    Rgb(142, 60, 46),
    Rgb(37, 22, 16),
    Rgb(189, 48, 49),
    Rgb(148, 63, 97),
    Rgb(92, 25, 29),
    Rgb(22, 126, 134),
    Rgb(58, 142, 140),
    Rgb(86, 44, 62),
    Rgb(20, 180, 133),
    Rgb(100, 100, 100),
    Rgb(216, 175, 147),
    Rgb(127, 167, 150),
];
