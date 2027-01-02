//! The chunk, its bytes, the registries and the seed.

use orewyn_shared::world::codec::{
    Neighbour, decode_chunk, decode_neighbours, decode_spawn, encode_chunk, encode_neighbours,
    encode_spawn,
};
use orewyn_shared::world::ticks::{SavedTick, TickPriority};
use orewyn_shared::world::{
    BlockEntity, BlockPos, Chunk, ChunkPos, Dimension, Formats, HeightmapKind, SectionLight,
    Status, StatusPlan, Strategy,
};
use proptest::prelude::*;

const FORMATS: Formats = Formats {
    blocks: Strategy::Blocks { global_bits: 15 },
    biomes: Strategy::Biomes { global_bits: 6 },
};

fn chunk() -> Chunk {
    Chunk::empty(
        ChunkPos { x: -3, z: 7 },
        Dimension::OVERWORLD,
        FORMATS,
        0,
        1,
    )
}

#[test]
fn blocks_and_biomes_are_read_and_written_by_world_position() {
    let mut c = chunk();
    assert_eq!(c.set_block(-45, -64, 120, 9), Some(0));
    assert_eq!(c.block(-45, -64, 120), Some(9));
    assert_eq!(c.block(-45, 319, 120), Some(0));
    assert_eq!(c.block(-45, 320, 120), None, "above the build height");
    assert_eq!(c.block(0, 0, 0), None, "another chunk");
    c.set_biome(-45, 100, 120, 5);
    assert_eq!(c.biome(-45, 100, 120), Some(5));
    assert_eq!(
        c.biome(-46, 100, 120),
        Some(1),
        "biomes are stored for each block"
    );
    assert_eq!(c.biome(-49, 100, 120), None);
}

#[test]
fn a_new_chunk_is_not_lit_and_that_differs_from_all_zero() {
    let mut c = chunk();
    assert!(!c.light.is_lit());
    assert_eq!(c.light_at(true, -45, 0, 120), None);
    c.light.make_mut().sky[5] = SectionLight::Uniform(0);
    assert_eq!(c.light_at(true, -45, 0, 120), Some(0), "lit and dark");
    c.light.make_mut().sky[5].set(3, 3, 3, 12);
    assert_eq!(c.light.sky[5].get(3, 3, 3), Some(12));
    assert_eq!(c.light.sky[5].get(4, 3, 3), Some(0));
}

fn busy_chunk() -> Chunk {
    let mut c = chunk();
    c.status = Status::Features;
    for i in 0..400u32 {
        c.set_block(
            -48 + (i % 16).cast_signed(),
            -60 + (i / 16).cast_signed(),
            112 + ((i * 7) % 16).cast_signed(),
            1 + (i * 37) % 700,
        );
    }
    c.set_biome(-48, 0, 112, 9);
    c.heightmaps
        .set_map(HeightmapKind::MotionBlocking, [71; 256]);
    c.heightmaps.set_map(HeightmapKind::WorldSurface, [72; 256]);
    c.light.make_mut().sky[3] = SectionLight::Uniform(15);
    c.light.make_mut().block[4].set(1, 2, 3, 7);
    let p = BlockPos {
        x: -40,
        y: 70,
        z: 115,
    };
    c.block_entities.make_mut().insert(
        p,
        BlockEntity {
            pos: p,
            nbt: vec![10, 0],
        },
    );
    let tick = SavedTick {
        pos: p,
        name: "minecraft:water".to_owned(),
        delay: -4,
        priority: TickPriority::ExtremelyHigh,
    };
    c.ticks.make_mut().blocks = vec![tick.clone()];
    c.ticks.make_mut().fluids = vec![tick];
    c.opaque = vec![10, 0, 0].into();
    c
}

#[test]
fn a_chunk_survives_its_bytes() {
    let c = busy_chunk();
    assert_eq!(decode_chunk(&encode_chunk(&c)).ok(), Some(c));
}

#[test]
fn a_chunk_with_direct_containers_survives_its_bytes() {
    let mut c = chunk();
    for i in 0..300u32 {
        c.set_block(
            -48,
            -64 + (i / 16).cast_signed(),
            112 + (i % 16).cast_signed(),
            i + 1,
        );
    }
    assert_eq!(decode_chunk(&encode_chunk(&c)).ok(), Some(c));
}

#[test]
fn damaged_bytes_give_an_error_and_never_a_panic() {
    let bytes = encode_chunk(&busy_chunk());
    for cut in (0..bytes.len()).step_by(97) {
        assert!(decode_chunk(&bytes[..cut]).is_err(), "cut at {cut}");
    }
    let mut longer = bytes;
    longer.push(0);
    assert!(decode_chunk(&longer).is_err());
}

#[test]
fn a_clone_counts_only_what_it_no_longer_shares() {
    let mut old = chunk();
    for section in 0..24 {
        old.set_block(-45, -64 + section * 16, 120, 9);
        old.light.make_mut().sky[5].set(3, 3, 3, 12);
    }
    let whole = old.bytes_apart(None);
    // 24 containers of 4 bits for each block, and what little else the chunk holds.
    assert!(
        (24 * 2048..24 * 2048 + 16 * 1024).contains(&whole),
        "{whole}"
    );
    let mut new = old.clone();
    let shared = old.bytes_apart(Some(&new));
    assert!(shared < 4096, "the chunk and its sections alone: {shared}");
    new.set_block(-45, -64, 120, 10);
    let one = old.bytes_apart(Some(&new)) - shared;
    assert!((2048..3072).contains(&one), "one container: {one}");
    new.light.make_mut().sky[5].set(3, 3, 3, 11);
    let lit = old.bytes_apart(Some(&new)) - shared - one;
    assert!(
        (2048..4096).contains(&lit),
        "one array and the two lists: {lit}"
    );
}

proptest! {
    #[test]
    fn any_bytes_are_refused_or_read(bytes in prop::collection::vec(any::<u8>(), 0..400)) {
        let _ = decode_chunk(&bytes);
        let _ = decode_neighbours(&bytes);
        let _ = decode_spawn(&bytes);
        let _ = StatusPlan::decode(&bytes);
    }
}

#[test]
fn the_small_tables_survive_their_bytes() {
    let neighbours = vec![Neighbour {
        dx: -1,
        dz: 1,
        chunk: vec![1, 2, 3],
    }];
    assert_eq!(
        decode_neighbours(&encode_neighbours(&neighbours)).ok(),
        Some(neighbours)
    );
    assert_eq!(decode_spawn(&encode_spawn(None)).ok(), Some(None));
    assert_eq!(
        decode_spawn(&encode_spawn(Some([1, -2, 3].into()))).ok(),
        Some(Some([1, -2, 3].into()))
    );
}
