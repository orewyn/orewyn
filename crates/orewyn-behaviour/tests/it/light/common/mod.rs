//! A small world for the rules: a few block states and chunks made of them.

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::many_single_char_names,
    clippy::cast_possible_truncation,
    reason = "tests fail loudly and use short names"
)]

use std::sync::Arc;

use orewyn_behaviour::light::{LightProps, StateLight, VanillaLighting};
use orewyn_shared::world::provider::NeighbourRef;
use orewyn_shared::world::{Chunk, ChunkLight, ChunkPos, Dimension, Formats, Strategy};

pub const AIR: u32 = 0;
pub const STONE: u32 = 1;
pub const TORCH: u32 = 2;
pub const WATER: u32 = 3;
pub const GLOWSTONE: u32 = 4;
pub const SLAB: u32 = 5;
pub const GLASS: u32 = 6;
pub const SIDE_PANE: u32 = 7;

/// A world one chunk section tall above and below zero: y from -16 to 15.
pub const DIM: Dimension = Dimension {
    min_y: -16,
    height: 32,
    sky_light: true,
};

pub fn lighting() -> VanillaLighting {
    let full = StateLight::full_face();
    let mut slab = [[0; 4]; 6];
    slab[0] = full; // a bottom slab: full below, nothing above, and no gap at the sides
    let mut pane = [[0; 4]; 6];
    pane[2] = full;
    pane[3] = full;
    let states = [
        StateLight::plain(0, 0),            // air
        StateLight::plain(0, 15),           // stone
        StateLight::plain(14, 0),           // torch
        StateLight::plain(0, 1),            // water
        StateLight::plain(15, 15),          // glowstone
        StateLight::with_faces(0, 0, slab), // slab
        StateLight::plain(0, 0),            // glass
        StateLight::with_faces(0, 0, pane), // a wall across north and south
    ];
    VanillaLighting::new(Arc::new(LightProps::from_states(&states).unwrap()))
}

pub fn formats() -> Formats {
    Formats {
        blocks: Strategy::Blocks { global_bits: 4 },
        biomes: Strategy::Biomes { global_bits: 1 },
    }
}

pub fn chunk(x: i32, z: i32) -> Chunk {
    Chunk::empty(ChunkPos { x, z }, DIM, formats(), AIR, 0)
}

/// A chunk with the blocks of `f` for every position that it returns a state for.
pub fn chunk_with(x: i32, z: i32, f: impl Fn(i32, i32, i32) -> Option<u32>) -> Chunk {
    let mut c = chunk(x, z);
    for bx in x * 16..x * 16 + 16 {
        for bz in z * 16..z * 16 + 16 {
            for y in -16..16 {
                if let Some(s) = f(bx, y, bz) {
                    c.set_block(bx, y, bz, s);
                }
            }
        }
    }
    c
}

pub fn neighbours<'a>(chunks: &[(i8, i8, &'a Chunk)]) -> Vec<NeighbourRef<'a>> {
    chunks
        .iter()
        .map(|(dx, dz, chunk)| NeighbourRef {
            dx: *dx,
            dz: *dz,
            chunk,
        })
        .collect()
}

/// A flat 3 by 3 of chunks with the same blocks; returns the light of the middle one.
pub fn light_with(f: impl Fn(i32, i32, i32) -> Option<u32> + Copy) -> (Chunk, ChunkLight) {
    let mut chunks = Vec::new();
    for dz in -1..=1 {
        for dx in -1..=1 {
            if dx != 0 || dz != 0 {
                chunks.push((dx as i8, dz as i8, chunk_with(dx, dz, f)));
            }
        }
    }
    let middle = chunk_with(0, 0, f);
    let refs: Vec<_> = chunks.iter().map(|(a, b, c)| (*a, *b, c)).collect();
    let light = lighting().light_chunk(&middle, &neighbours(&refs)).unwrap();
    (middle, light)
}

pub fn sky(c: &Chunk, l: &ChunkLight, x: i32, y: i32, z: i32) -> u8 {
    let mut c = c.clone();
    c.light = l.clone();
    c.light_at(true, x, y, z).unwrap()
}

pub fn block(c: &Chunk, l: &ChunkLight, x: i32, y: i32, z: i32) -> u8 {
    let mut c = c.clone();
    c.light = l.clone();
    c.light_at(false, x, y, z).unwrap()
}
