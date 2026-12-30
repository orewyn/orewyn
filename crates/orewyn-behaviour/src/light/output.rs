//! From the bit planes of levels back to the light of the chunk.

use orewyn_shared::world::{LIGHT_BYTES, SectionLight};
use std::sync::Arc;

use crate::vanilla::light::bits::{ONES, spread_bits};
use crate::vanilla::light::grid::{Grid, WIDTH};
use crate::vanilla::light::spread::{Lit, Planes};

/// The light of the middle chunk in one layer: one entry per chunk section plus one below and
/// one above. A chunk section above the band that the light spread in, or above the grid, is
/// all `above`; one below the band is dark. Without `lit` there is no band and no light.
pub fn layer(grid: &Grid<'_>, lit: Option<&Lit>, above: u8) -> Vec<SectionLight> {
    (0..grid.sections + 2)
        .map(|s| match lit {
            _ if s >= grid.layers => SectionLight::Uniform(above),
            None => SectionLight::Uniform(0),
            Some(lit) if s * 16 + 1 > *lit.ys.end() => SectionLight::Uniform(above),
            Some(lit) if s * 16 + 16 < *lit.ys.start() => SectionLight::Uniform(0),
            Some(lit) => section(&lit.planes, s),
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
    let mut data = [0u8; LIGHT_BYTES];
    for (bytes, word) in data.as_chunks_mut::<8>().0.iter_mut().zip(words) {
        *bytes = word.to_le_bytes();
    }
    SectionLight::Data(Arc::new(data))
}
