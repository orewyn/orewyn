//! The bit mask engine against a second engine that works one cell at a time, on random worlds
//! with every kind of state: opaque, plain, dense, shaped and glowing, in any mix, at any height,
//! with any neighbours missing.

#![allow(
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    reason = "tests fail loudly"
)]

use crate::vanilla::light::reference;

use std::sync::Arc;

use orewyn::vanilla::light::{LightProps, Mask, StateLight, VanillaLighting};
use orewyn_shared::world::provider::NeighbourRef;
use orewyn_shared::world::{Chunk, ChunkPos, Dimension, Formats, Strategy};
use proptest::prelude::*;

const DIM: Dimension = Dimension {
    min_y: -32,
    height: 96,
    sky_light: true,
};

/// State 0 is air; the rest cover each rule of the engine.
fn states() -> Vec<StateLight> {
    let full = StateLight::full_face();
    let none: Mask = [0; 4];
    let half: Mask = [u64::MAX, u64::MAX, 0, 0];
    let other: Mask = [0, 0, u64::MAX, u64::MAX];
    let shape =
        |emission, dampening, faces: [Mask; 6]| StateLight::with_faces(emission, dampening, faces);
    vec![
        StateLight::plain(0, 0).as_air(),
        StateLight::plain(0, 15),
        StateLight::plain(0, 0),
        StateLight::plain(0, 1),
        StateLight::plain(0, 3),
        StateLight::plain(0, 14),
        StateLight::plain(14, 0),
        StateLight::plain(15, 15),
        StateLight::plain(7, 3),
        shape(0, 0, [full, none, none, none, none, none]),
        shape(0, 0, [none, full, none, none, none, none]),
        shape(0, 0, [none, none, full, full, none, none]),
        shape(0, 0, [none, none, none, none, full, full]),
        shape(0, 0, [half, half, half, other, half, other]),
        shape(10, 2, [full, none, half, other, none, full]),
        shape(12, 15, [none, full, full, none, half, none]),
    ]
}

/// A layer of blocks between two heights: each block is `state` with one chance in `one_in`.
#[derive(Debug, Clone)]
struct Band {
    from: i32,
    thickness: i32,
    state: u32,
    one_in: u64,
}

fn bands() -> impl Strategy_<Value = Vec<Band>> {
    let states = states().len() as u32;
    proptest::collection::vec(
        (DIM.min_y..64, 1..40, 0..states, 1u64..40).prop_map(|(from, thickness, state, one_in)| {
            Band {
                from,
                thickness,
                state,
                one_in: if one_in > 20 { 1 } else { one_in },
            }
        }),
        1..8,
    )
}

use proptest::strategy::Strategy as Strategy_;

fn chunk(x: i32, z: i32, seed: u64, bands: &[Band], sky_light: bool) -> Chunk {
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 4 },
        biomes: Strategy::Biomes { global_bits: 1 },
    };
    let mut c = Chunk::empty(
        ChunkPos { x, z },
        Dimension { sky_light, ..DIM },
        formats,
        0,
        0,
    );
    let mut random = seed | 1;
    for band in bands {
        for y in band.from..(band.from + band.thickness).min(64) {
            for bz in z * 16..z * 16 + 16 {
                for bx in x * 16..x * 16 + 16 {
                    random ^= random << 13;
                    random ^= random >> 7;
                    random ^= random << 17;
                    if random.is_multiple_of(band.one_in) {
                        c.set_block(bx, y, bz, band.state);
                    }
                }
            }
        }
    }
    c
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn both_engines_give_the_same_light(worlds in bands(), seed in any::<u64>(), missing in 0u16..512, sky_light in any::<bool>()) {
        let props = Arc::new(LightProps::from_states(&states()).unwrap());
        let chunks: Vec<(i8, i8, Chunk)> = (0..9)
            .map(|i| {
                let (dx, dz) = ((i % 3) as i8 - 1, (i / 3) as i8 - 1);
                (dx, dz, chunk(dx.into(), dz.into(), seed.wrapping_mul(i + 2), &worlds, sky_light))
            })
            .collect();
        let around: Vec<NeighbourRef<'_>> = chunks
            .iter()
            .enumerate()
            // A bit of `missing` drops a neighbour, but most cases keep most of them.
            .filter(|(i, _)| *i != 4 && (missing >> i & 1 == 0 || !seed.is_multiple_of(4)))
            .map(|(_, (dx, dz, chunk))| NeighbourRef { dx: *dx, dz: *dz, chunk })
            .collect();
        let middle = &chunks[4].2;
        let want = reference::light(&props, middle, &around);
        let got = VanillaLighting::new(Arc::clone(&props)).light_chunk(middle, &around).unwrap();
        for (name, got, want) in [("sky", &got.sky, &want.sky), ("block", &got.block, &want.block)] {
            for (s, (got, want)) in got.iter().zip(want).enumerate() {
                for i in 0..4096 {
                    let (x, y, z) = (i & 15, i >> 8, (i >> 4) & 15);
                    prop_assert_eq!(got.get(x, y, z), want.get(x, y, z), "{} section {} at {} {} {}", name, s, x, y, z);
                }
                prop_assert!(got == want, "{} section {} has another form", name, s);
            }
            prop_assert_eq!(got.len(), want.len());
        }
    }
}
