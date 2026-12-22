//! From the bit planes of levels back to the light of the chunk.

use loam_world::{LIGHT_BYTES, SectionLight};

use crate::grid::{Grid, WIDTH};
use crate::spread::Planes;

/// Every nibble of a word set to 1.
const ONES: u64 = 0x1111_1111_1111_1111;

/// Moves bit `i` of 16 bits to bit `4 * i`.
fn spread_bits(bits: u64) -> u64 {
    let v = (bits | bits << 24) & 0x0000_00FF_0000_00FF;
    let v = (v | v << 12) & 0x000F_000F_000F_000F;
    let v = (v | v << 6) & 0x0303_0303_0303_0303;
    (v | v << 3) & ONES
}

/// The light of the middle chunk in one layer: one entry per chunk section plus one below and
/// one above. Sections above the grid are all `above`.
pub fn layer(grid: &Grid<'_>, planes: &Planes, above: u8) -> Vec<SectionLight> {
    (0..grid.sections + 2)
        .map(|s| {
            if s < grid.layers {
                section(planes, s)
            } else {
                SectionLight::Uniform(above)
            }
        })
        .collect()
}

fn section(planes: &Planes, s: usize) -> SectionLight {
    let mut words = [0u64; LIGHT_BYTES / 8];
    for (r, word) in words.iter_mut().enumerate() {
        // The middle chunk starts at bit 17 and row 17 of a layer.
        let row = (s * 16 + 1 + r / 16) * WIDTH + 17 + r % 16;
        for (b, plane) in planes.iter().enumerate() {
            *word |= spread_bits(plane[row] >> 17 & 0xFFFF) << b;
        }
    }
    let first = words[0] & 15;
    if words.iter().all(|w| *w == first * ONES) {
        return SectionLight::Uniform(u8::try_from(first).unwrap_or(0));
    }
    let mut data = Box::new([0u8; LIGHT_BYTES]);
    for (bytes, word) in data.chunks_exact_mut(8).zip(words) {
        bytes.copy_from_slice(&word.to_le_bytes());
    }
    SectionLight::Data(data)
}
