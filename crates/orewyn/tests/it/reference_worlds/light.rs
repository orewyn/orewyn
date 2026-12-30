//! `vanilla:lighting` against the light that the vanilla server computed, for every recorded
//! seed in all three dimensions. The client test (the parent module) shows the path to a
//! player with one seed.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::common::reference::{Reference, find};
use crate::common::vanilla;
use orewyn::vanilla::light::{LightProps, VanillaLighting};
use orewyn_shared::world::provider::NeighbourRef;
use orewyn_shared::world::{Chunk, DimensionType, Status};

/// The chunks lit of each seed. A full recording holds about 1,000, which is slow in a debug
/// build; `OREWYN_PARITY_ALL=1` lights them all.
const SAMPLE: usize = 256;

/// The recorded chunk and its 8 neighbours, row by row. `None` unless all are `full`: vanilla
/// lit the chunk with every block that can reach it only then.
fn square(
    reference: &Reference,
    read: &mut BTreeMap<(i32, i32), Option<Chunk>>,
    (x, z): (i32, i32),
) -> Option<Vec<Chunk>> {
    (-1..=1)
        .flat_map(|dz| (-1..=1).map(move |dx| (x + dx, z + dz)))
        .map(|(x, z)| {
            let chunk = read
                .entry((x, z))
                .or_insert_with(|| reference.try_chunk(x, z));
            chunk.clone().filter(|c| c.status == Status::Full)
        })
        .collect()
}

/// The cells of the middle chunk of `square` that get another light than the recorded one.
fn wrong(lighting: &VanillaLighting, square: &[Chunk]) -> usize {
    let neighbours: Vec<_> = (-1i8..=1)
        .flat_map(|dz| (-1i8..=1).map(move |dx| (dx, dz)))
        .zip(square)
        .filter(|(offset, _)| *offset != (0, 0))
        .map(|((dx, dz), chunk)| NeighbourRef { dx, dz, chunk })
        .collect();
    let want = &square[4];
    let mut got = want.clone();
    got.light = lighting.light_chunk(want, &neighbours).unwrap().into();
    let dimension = want.dimension;
    let (x0, z0) = (want.pos.x * 16, want.pos.z * 16);
    let ys = dimension.min_y..dimension.min_y + dimension.height;
    ys.flat_map(|y| (0..256).map(move |i| (x0 + i % 16, y, z0 + i / 16)))
        .map(|(x, y, z)| {
            let differs = |sky| got.light_at(sky, x, y, z) != want.light_at(sky, x, y, z);
            usize::from(dimension.sky_light && differs(true)) + usize::from(differs(false))
        })
        .sum()
}

fn lights_like_vanilla(dimension_type: &'static str) {
    let references = find(dimension_type, "light");
    if references.is_empty() {
        return;
    }
    let report = std::fs::read_to_string(vanilla::dir().join("reports/light.json")).unwrap();
    let lighting = VanillaLighting::new(Arc::new(LightProps::from_report(&report).unwrap()));
    let limit = if std::env::var_os("OREWYN_PARITY_ALL").is_some() {
        usize::MAX
    } else {
        SAMPLE
    };
    for reference in references {
        let mut read = BTreeMap::new();
        let mut lit = 0;
        let mut differ = Vec::new();
        for at in reference.targets() {
            if lit == limit {
                break;
            }
            let Some(square) = square(&reference, &mut read, at) else {
                continue;
            };
            let cells = wrong(&lighting, &square);
            if cells > 0 {
                differ.push((at, cells));
            }
            lit += 1;
        }
        let seed = reference.seed;
        assert!(lit > 0, "seed {seed}: no chunk to light");
        assert_eq!(differ, [], "seed {seed}: chunks and their wrong cells");
    }
}

#[test]
fn every_recorded_overworld_seed_is_lit_like_vanilla() {
    lights_like_vanilla(DimensionType::OVERWORLD);
}

#[test]
fn every_recorded_nether_seed_is_lit_like_vanilla() {
    lights_like_vanilla(DimensionType::THE_NETHER);
}

#[test]
fn every_recorded_end_seed_is_lit_like_vanilla() {
    lights_like_vanilla(DimensionType::THE_END);
}
