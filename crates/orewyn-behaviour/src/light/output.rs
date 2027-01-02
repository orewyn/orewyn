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

/// The 256 rows of the middle chunk in the chunk section `s` of one plane, 16 bits each.
fn middle(plane: &[u64], s: usize) -> [u64; 256] {
    let mut rows = [0; 256];
    for (y, rows) in rows.as_chunks_mut::<16>().0.iter_mut().enumerate() {
        // The middle chunk starts at bit 17 and row 17 of a layer.
        let start = (s * 16 + 1 + y) * WIDTH + 17;
        for (row, bits) in rows.iter_mut().zip(&plane[start..start + 16]) {
            *row = bits >> 17 & 0xFFFF;
        }
    }
    rows
}

fn section(planes: &Planes, s: usize) -> SectionLight {
    // The bits of the level that every cell has, and the planes in which the cells differ:
    // most sections are open sky or solid ground, and have no such plane.
    let mut same = 0u8;
    let mut mixed = [None; 4];
    for ((b, plane), mixed) in planes.iter().enumerate().zip(&mut mixed) {
        let rows = middle(plane, s);
        let (any, all) = rows
            .iter()
            .fold((0, 0xFFFF), |(any, all), bits| (any | bits, all & bits));
        match (any, all) {
            (0, _) => {}
            (_, 0xFFFF) => same |= 1 << b,
            _ => *mixed = Some(rows),
        }
    }
    if mixed.iter().all(Option::is_none) {
        return SectionLight::Uniform(same);
    }
    let mut words = [u64::from(same) * ONES; LIGHT_BYTES / 8];
    for (b, rows) in mixed.iter().enumerate() {
        for (word, bits) in words.iter_mut().zip(rows.iter().flatten()) {
            *word |= spread_bits(*bits) << b;
        }
    }
    let mut data = [0u8; LIGHT_BYTES];
    for (bytes, word) in data.as_chunks_mut::<8>().0.iter_mut().zip(words) {
        *bytes = word.to_le_bytes();
    }
    SectionLight::Data(Arc::new(data))
}
