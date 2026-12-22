//! From the grid of levels back to the light of the chunk.

use loam_world::{ChunkLight, LIGHT_BYTES, SectionLight};

use crate::light::grid::Grid;

/// The light of the middle chunk: one entry per chunk section plus one below and one above.
/// Without `sky` levels, the sky layer is zero everywhere.
pub fn chunk_light(grid: &Grid, sky: Option<&[u8]>, block: &[u8]) -> ChunkLight {
    let layer = |levels: &[u8]| {
        (0..grid.sections + 2)
            .map(|s| section(levels, s))
            .collect::<Vec<_>>()
    };
    ChunkLight {
        sky: sky.map_or_else(|| vec![SectionLight::Uniform(0); grid.sections + 2], layer),
        block: layer(block),
    }
}

fn section(levels: &[u8], s: usize) -> SectionLight {
    let mut data = Box::new([0u8; LIGHT_BYTES]);
    let first = levels[Grid::index(17, s * 16 + 1, 17)];
    let mut uniform = true;
    for i in 0..4096 {
        let (x, y, z) = (i & 15, i >> 8, (i >> 4) & 15);
        let level = levels[Grid::index(17 + x, s * 16 + 1 + y, 17 + z)];
        uniform &= level == first;
        data[i >> 1] |= level << ((i & 1) * 4);
    }
    if uniform {
        SectionLight::Uniform(first)
    } else {
        SectionLight::Data(data)
    }
}
