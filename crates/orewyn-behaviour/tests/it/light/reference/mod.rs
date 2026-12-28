//! A second light engine, one cell at a time, that the fast engine is compared with.
//!
//! It states vanilla's rules as directly as possible: a byte for each cell, the whole height of
//! the dimension, and a queue for each level. It is the engine that shipped before the bit mask
//! one. Change it only when vanilla's rules change.

#![allow(
    clippy::unwrap_used,
    clippy::many_single_char_names,
    clippy::cast_possible_truncation,
    reason = "test code"
)]

use std::sync::Arc;

use orewyn_behaviour::light::{LightProps, StateLight, VanillaLighting};
use orewyn_shared::world::provider::NeighbourRef;
use orewyn_shared::world::{Chunk, ChunkLight, LIGHT_BYTES, SectionLight};
use proptest::prelude::*;

const W: usize = 50;

struct Cells<'a> {
    props: &'a LightProps,
    /// One state per cell, `None` for wall.
    states: Vec<Option<&'a StateLight>>,
    sections: usize,
    only_air: [Vec<bool>; 9],
}

fn index(x: usize, y: usize, z: usize) -> usize {
    (y * W + z) * W + x
}

fn cells<'a>(props: &'a LightProps, chunks: &[(i8, i8, &Chunk)], sections: usize) -> Cells<'a> {
    let rows = (sections + 2) * 16 + 2;
    let mut c = Cells {
        props,
        states: vec![None; W * W * rows],
        sections,
        only_air: std::array::from_fn(|_| vec![true; sections]),
    };
    let air = props.get(props.air());
    for &(dx, dz, chunk) in chunks {
        let at = |d: i8| usize::try_from(d + 1).unwrap();
        let (sx, sz) = (at(dx), at(dz));
        for y in 1..rows - 1 {
            for z in 0..16 {
                for x in 0..16 {
                    let section = (y - 1) / 16;
                    let state = section
                        .checked_sub(1)
                        .and_then(|s| chunk.sections.get(s))
                        .map_or(air, |s| props.get(props.class(s.block(x, (y - 1) % 16, z))));
                    if !state.air {
                        c.only_air[sx + sz * 3][section - 1] = false;
                    }
                    c.states[index(sx * 16 + 1 + x, y, sz * 16 + 1 + z)] = Some(state);
                }
            }
        }
    }
    c
}

fn spread(cells: &Cells<'_>, light: &mut [u8]) {
    let (layer, row) = ((W * W).cast_signed(), W.cast_signed());
    let steps = [-layer, layer, -row, row, -1, 1];
    for level in (2..=15u8).rev() {
        for from in 0..light.len() {
            if light[from] != level {
                continue;
            }
            let from_state = cells.states[from].unwrap();
            for (dir, step) in steps.iter().enumerate() {
                let to = from.checked_add_signed(*step).unwrap();
                let Some(to_state) = cells.states[to] else {
                    continue;
                };
                let Some(new) = level.checked_sub(to_state.cost()) else {
                    continue;
                };
                if new > light[to] && !from_state.occludes(to_state, dir) {
                    light[to] = new;
                }
            }
        }
    }
}

/// The lowest row of the column with full sky light, or 0 when it is open to the bottom.
fn lowest_source(cells: &Cells<'_>, x: usize, z: usize) -> usize {
    let chunk = (x - 1) / 16 + (z - 1) / 16 * 3;
    let air = cells.props.get(cells.props.air());
    let mut above = air;
    for s in (0..cells.sections).rev() {
        if cells.only_air[chunk][s] {
            above = air;
            continue;
        }
        let top = (s + 2) * 16;
        for y in (top - 15..=top).rev() {
            let below = cells.states[index(x, y, z)].unwrap();
            if below.dampening != 0 || above.occludes(below, 0) {
                return y + 1;
            }
            above = below;
        }
    }
    0
}

fn layer(cells: &Cells<'_>, light: &[u8]) -> Vec<SectionLight> {
    (0..cells.sections + 2)
        .map(|s| {
            let mut data = Box::new([0u8; LIGHT_BYTES]);
            for i in 0..4096 {
                let (x, y, z) = (i & 15, i >> 8, (i >> 4) & 15);
                let level = light[index(17 + x, s * 16 + 1 + y, 17 + z)];
                data[i >> 1] |= level << ((i & 1) * 4);
            }
            let first = data[0] & 15;
            if data.iter().all(|b| *b == first * 17) {
                SectionLight::Uniform(first)
            } else {
                SectionLight::Data(data)
            }
        })
        .collect()
}

/// The light of `middle` with these neighbours.
pub fn light(props: &LightProps, middle: &Chunk, around: &[NeighbourRef<'_>]) -> ChunkLight {
    let mut chunks = vec![(0, 0, middle)];
    chunks.extend(around.iter().map(|n| (n.dx, n.dz, n.chunk)));
    let cells = cells(props, &chunks, middle.dimension.sections());
    let top = (cells.sections + 2) * 16;
    let mut sky = vec![0u8; cells.states.len()];
    for z in 1..W - 1 {
        for x in 1..W - 1 {
            if cells.states[index(x, 1, z)].is_none() {
                continue;
            }
            let lowest = lowest_source(&cells, x, z);
            for y in lowest.max(1)..=top {
                sky[index(x, y, z)] = 15;
            }
        }
    }
    spread(&cells, &mut sky);
    let mut block: Vec<u8> = cells
        .states
        .iter()
        .map(|s| s.map_or(0, |s| s.emission))
        .collect();
    spread(&cells, &mut block);
    // A dimension without sky light has none, as in vanilla.
    if !middle.dimension.sky_light {
        sky.fill(0);
    }
    ChunkLight {
        sky: layer(&cells, &sky),
        block: layer(&cells, &block),
    }
}

/// Lights the middle one of a 3 by 3 of chunks with both engines and holds the fast one to this
/// one. `chunk` makes the chunk `i` of the nine at its position, and `keep` says which of the
/// eight neighbours are there.
pub fn compare(
    props: &Arc<LightProps>,
    chunk: impl Fn(usize, i32, i32) -> Chunk,
    keep: impl Fn(usize) -> bool,
) -> Result<(), TestCaseError> {
    let chunks: Vec<(i8, i8, Chunk)> = (0..9usize)
        .map(|i| {
            let (dx, dz) = ((i % 3) as i8 - 1, (i / 3) as i8 - 1);
            (dx, dz, chunk(i, dx.into(), dz.into()))
        })
        .collect();
    let around: Vec<NeighbourRef<'_>> = chunks
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != 4 && keep(*i))
        .map(|(_, (dx, dz, chunk))| NeighbourRef {
            dx: *dx,
            dz: *dz,
            chunk,
        })
        .collect();
    let middle = &chunks[4].2;
    let want = light(props, middle, &around);
    let got = VanillaLighting::new(Arc::clone(props))
        .light_chunk(middle, &around)
        .unwrap();
    for (name, got, want) in [
        ("sky", &got.sky, &want.sky),
        ("block", &got.block, &want.block),
    ] {
        prop_assert_eq!(got.len(), want.len());
        for (s, (got, want)) in got.iter().zip(want).enumerate() {
            for i in 0..4096 {
                let (x, y, z) = (i & 15, i >> 8, (i >> 4) & 15);
                prop_assert_eq!(
                    got.get(x, y, z),
                    want.get(x, y, z),
                    "{} section {} at {} {} {}",
                    name,
                    s,
                    x,
                    y,
                    z
                );
            }
            prop_assert!(got == want, "{} section {} has another form", name, s);
        }
    }
    Ok(())
}
