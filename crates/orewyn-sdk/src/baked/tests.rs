//! The stamping of a blueprint into a chunk.
#![allow(clippy::unwrap_used, reason = "tests")]

use alloc::string::String;

use orewyn_satchel::blueprint::Blueprint;
use orewyn_satchel::geom::BlockPos;
use orewyn_world::{Chunk, ChunkPos, Dimension, Formats, HeightmapKind, Strategy};

use super::stamp;

fn state(name: &str) -> Result<u32, String> {
    match name {
        "minecraft:air" => Ok(0),
        "minecraft:stone" => Ok(1),
        other => Err(String::from(other)),
    }
}

fn chunk(x: i32, z: i32) -> Chunk {
    let dimension = Dimension {
        min_y: -64,
        height: 384,
        sky_light: true,
    };
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 15 },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    Chunk::empty(ChunkPos { x, z }, dimension, formats, 0, 0)
}

#[test]
fn only_the_part_inside_the_chunk_is_painted() {
    let mut build = Blueprint::new();
    build.fill(
        BlockPos::new(-2, 63, 0),
        BlockPos::new(1, 63, 0),
        "minecraft:stone",
    );
    let mut chunk = chunk(-1, 0);
    stamp(&build, &mut chunk, state).unwrap();
    assert_eq!(chunk.block(-2, 63, 0), Some(1));
    assert_eq!(chunk.block(-1, 63, 0), Some(1));
    assert_eq!(chunk.block(-3, 63, 0), Some(0));
}

#[test]
fn heightmaps_see_through_the_air_that_carves_a_column() {
    let mut build = Blueprint::new();
    build.fill(
        BlockPos::new(0, 60, 0),
        BlockPos::new(0, 70, 0),
        "minecraft:stone",
    );
    build.fill(
        BlockPos::new(0, 64, 0),
        BlockPos::new(0, 70, 0),
        "minecraft:air",
    );
    let mut chunk = chunk(0, 0);
    stamp(&build, &mut chunk, state).unwrap();
    // The top stone is at y 63, 127 blocks above y -64; the map holds one more.
    let kind = HeightmapKind::WorldSurface;
    assert_eq!(chunk.heightmaps.get(kind, 0, 0), Some(128));
    assert_eq!(chunk.heightmaps.get(kind, 1, 0), Some(0));
}

#[test]
fn an_unknown_block_names_itself() {
    let mut build = Blueprint::new();
    build.set(BlockPos::new(0, 0, 0), "minecraft:nope");
    let err = stamp(&build, &mut chunk(0, 0), state).unwrap_err();
    assert_eq!(err, "minecraft:nope");
}
