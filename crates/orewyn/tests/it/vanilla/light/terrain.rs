//! The bit mask engine against the engine that works one cell at a time, on worlds shaped like
//! terrain: each chunk has its own surface, shafts and tunnels open the underground, and lamps
//! sit at any depth. Light is spread only in the heights that it can reach and only as far
//! from the middle chunk as it can come back from; these worlds put light at the edges of both.

#![allow(
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    reason = "tests fail loudly"
)]

use crate::vanilla::light::reference;

use std::sync::Arc;

use orewyn::vanilla::light::{LightProps, StateLight, VanillaLighting};
use orewyn_shared::world::provider::NeighbourRef;
use orewyn_shared::world::{Chunk, ChunkPos, Dimension, Formats, Strategy};
use proptest::prelude::*;
use proptest::strategy::Strategy as Strategy_;

const DIM: Dimension = Dimension {
    min_y: -64,
    height: 256,
    sky_light: true,
};
const TOP: i32 = DIM.min_y + DIM.height;

const AIR: u32 = 0;
const STONE: u32 = 1;
const WATER: u32 = 2;
/// The last of the states that a mark may put down: water, a lamp, a dim lamp, a slab.
const SLAB: u32 = 5;

fn props() -> Arc<LightProps> {
    let mut slab = [[0; 4]; 6];
    slab[0] = StateLight::full_face();
    let states = [
        StateLight::plain(0, 0).as_air(),
        StateLight::plain(0, 15),
        StateLight::plain(0, 1),
        StateLight::plain(15, 0),
        StateLight::plain(6, 0),
        StateLight::with_faces(0, 0, slab),
    ];
    Arc::new(LightProps::from_states(&states).unwrap())
}

/// What is cut into the stone or put into it, in world coordinates over the 3 by 3 chunks.
#[derive(Debug, Clone)]
enum Mark {
    /// Air from the top of the world down to `to`, and beside its foot a covered pit that goes
    /// `pit` blocks further down: the only light there is what the shaft passes on.
    Shaft { x: i32, z: i32, to: i32, pit: i32 },
    /// Air along `x` (or along `z`) at one height, from one side of the world to the other.
    Tunnel { y: i32, across: i32, along_x: bool },
    /// One block of a state.
    Block { x: i32, y: i32, z: i32, state: u32 },
}

fn marks() -> impl Strategy_<Value = Vec<Mark>> {
    let side = -16..32;
    let height = DIM.min_y..TOP;
    let mark = prop_oneof![
        (side.clone(), side.clone(), height.clone(), 0..20)
            .prop_map(|(x, z, to, pit)| Mark::Shaft { x, z, to, pit }),
        (height.clone(), side.clone(), any::<bool>())
            .prop_map(|(y, across, along_x)| { Mark::Tunnel { y, across, along_x } }),
        (side.clone(), height, side, WATER..=SLAB).prop_map(|(x, y, z, state)| Mark::Block {
            x,
            y,
            z,
            state
        }),
    ];
    proptest::collection::vec(mark, 0..24)
}

/// A chunk of stone up to `surface`, with the marks that fall into it.
fn chunk(x: i32, z: i32, surface: i32, marks: &[Mark]) -> Chunk {
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 4 },
        biomes: Strategy::Biomes { global_bits: 1 },
    };
    let mut c = Chunk::empty(ChunkPos { x, z }, DIM, formats, AIR, 0);
    let (xs, zs) = (x * 16..x * 16 + 16, z * 16..z * 16 + 16);
    for y in DIM.min_y..surface {
        for bz in zs.clone() {
            for bx in xs.clone() {
                c.set_block(bx, y, bz, STONE);
            }
        }
    }
    for mark in marks {
        match *mark {
            Mark::Shaft { x, z, to, pit } => {
                (to..TOP).for_each(|y| {
                    c.set_block(x, y, z, AIR);
                });
                (to - pit..=to).for_each(|y| {
                    c.set_block(x + 1, y, z, AIR);
                });
            }
            Mark::Tunnel { y, across, along_x } => (-16..32).for_each(|along| {
                let (x, z) = if along_x {
                    (along, across)
                } else {
                    (across, along)
                };
                c.set_block(x, y, z, AIR);
            }),
            Mark::Block { x, y, z, state } => {
                c.set_block(x, y, z, state);
            }
        }
    }
    c
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn terrain_is_lit_as_one_cell_at_a_time(
        surfaces in proptest::collection::vec(DIM.min_y..TOP, 9),
        marks in marks(),
        missing in 0u16..512,
    ) {
        let props = props();
        let chunks: Vec<(i8, i8, Chunk)> = (0..9usize)
            .map(|i| {
                let (dx, dz) = ((i % 3) as i8 - 1, (i / 3) as i8 - 1);
                (dx, dz, chunk(dx.into(), dz.into(), surfaces[i], &marks))
            })
            .collect();
        let around: Vec<NeighbourRef<'_>> = chunks
            .iter()
            .enumerate()
            // One case in four drops the neighbours that `missing` names.
            .filter(|(i, _)| *i != 4 && (missing >> i & 1 == 0 || surfaces[0] % 4 != 0))
            .map(|(_, (dx, dz, chunk))| NeighbourRef { dx: *dx, dz: *dz, chunk })
            .collect();
        let middle = &chunks[4].2;
        let want = reference::light(&props, middle, &around);
        let got = VanillaLighting::new(Arc::clone(&props)).light_chunk(middle, &around).unwrap();
        for (name, got, want) in [("sky", &got.sky, &want.sky), ("block", &got.block, &want.block)] {
            prop_assert_eq!(got.len(), want.len());
            for (s, (got, want)) in got.iter().zip(want).enumerate() {
                for i in 0..4096 {
                    let (x, y, z) = (i & 15, i >> 8, (i >> 4) & 15);
                    prop_assert_eq!(got.get(x, y, z), want.get(x, y, z), "{} section {} at {} {} {}", name, s, x, y, z);
                }
                prop_assert!(got == want, "{} section {} has another form", name, s);
            }
        }
    }
}
