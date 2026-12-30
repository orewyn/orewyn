//! The storage provider: save, close, open again; and a world of another version.
#![allow(missing_docs, reason = "a test file")]

use crate::helpers::{VERSION, codec, overworld, stone_chunk};
use orewyn_anvil::{AnvilStorage, WorldFolder};
use orewyn_model::model::world_storage::WorldStorage;
use orewyn_shared::world::{Chunk, ChunkPos, DimensionType, Preset, SectionLight, Status};

#[test]
fn saved_chunks_come_back_after_a_restart_and_the_seed_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let path = path.to_str().unwrap();
    let storage = AnvilStorage::new(codec(VERSION));
    let meta = storage.open("orewyn:world", path, &overworld()).unwrap();
    assert_eq!((meta.seed, meta.spawn), (None, None));
    storage
        .world_ready("orewyn:world", 424_242, Some((8, 70, -8)), &Preset::Normal)
        .unwrap();
    let chunks: Vec<Chunk> = [(0, 0), (-1, 3), (40, -33)]
        .into_iter()
        .map(|(x, z)| stone_chunk(&codec(VERSION), x, z))
        .collect();
    storage.save("orewyn:world", &chunks).unwrap();
    storage.close("orewyn:world").unwrap();

    let again = AnvilStorage::new(codec(VERSION));
    let meta = again.open("orewyn:world", path, &overworld()).unwrap();
    assert_eq!((meta.seed, meta.spawn), (Some(424_242), Some((8, 70, -8))));
    let pos = [
        ChunkPos { x: -1, z: 3 },
        ChunkPos { x: 5, z: 5 },
        ChunkPos { x: 40, z: -33 },
    ];
    let loaded = again.load("orewyn:world", &pos).unwrap();
    assert_eq!(loaded[0].as_ref().unwrap().block(-16, -64, 48), Some(1));
    assert!(loaded[1].is_none());
    assert_eq!(loaded[2].as_ref().unwrap().block(640, -64, -528), Some(1));
    // Vanilla's names for the files.
    let world = WorldFolder::new(path);
    assert!(world.level_dat().exists() && world.session_lock().exists());
    assert!(
        world
            .dimension_dir("minecraft:overworld")
            .unwrap()
            .join("region/r.0.0.mca")
            .exists()
    );
}

#[test]
fn a_world_of_another_data_version_is_refused_with_0_1_4() {
    let dir = tempfile::tempdir().unwrap();
    WorldFolder::new(dir.path())
        .write_level_info("old", 7, (0, 64, 0), 3_000, &Preset::Normal)
        .unwrap();
    let err = AnvilStorage::new(codec(VERSION))
        .open("orewyn:world", dir.path().to_str().unwrap(), &overworld())
        .unwrap_err();
    assert!(err.contains("3000") && err.contains("0.1.4"), "{err}");
}

#[test]
fn a_world_that_has_a_seed_is_not_rewritten() {
    let dir = tempfile::tempdir().unwrap();
    WorldFolder::new(dir.path())
        .write_level_info("vanilla", 99, (1, 2, 3), VERSION, &Preset::Normal)
        .unwrap();
    let storage = AnvilStorage::new(codec(VERSION));
    let meta = storage
        .open("orewyn:world", dir.path().to_str().unwrap(), &overworld())
        .unwrap();
    assert_eq!(meta.seed, Some(99));
    storage
        .world_ready("orewyn:world", 5, Some((9, 9, 9)), &Preset::Normal)
        .unwrap();
    let info = WorldFolder::new(dir.path()).read_level_info().unwrap();
    assert_eq!((info.seed, info.spawn), (Some(99), Some((1, 2, 3))));
}

#[test]
fn a_new_world_with_no_region_files_has_no_chunks() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fresh");
    let path = path.to_str().unwrap();
    let storage = AnvilStorage::new(codec(VERSION));
    storage.open("orewyn:world", path, &overworld()).unwrap();
    let loaded = storage
        .load(
            "orewyn:world",
            &[ChunkPos { x: -1, z: -1 }, ChunkPos { x: 3, z: -4 }],
        )
        .unwrap();
    assert!(loaded.iter().all(Option::is_none));
}

/// The vanilla server writes no sky light for the chunk sections above the terrain: they are
/// open sky.
#[test]
fn sky_light_left_out_above_the_terrain_is_full() {
    let codec = codec(VERSION);
    let mut chunk = stone_chunk(&codec, 0, 0);
    let layers = chunk.light.sky.len();
    chunk.light.make_mut().block = vec![SectionLight::Uniform(0); layers];
    // Dark in the stone, one lit layer, then nothing written.
    chunk.light.make_mut().sky = vec![SectionLight::Uniform(0); layers];
    chunk.light.make_mut().sky[2] = SectionLight::Uniform(15);

    let read = codec.decode(&codec.encode(&chunk).unwrap()).unwrap();

    assert_eq!(read.light.sky[..2], chunk.light.sky[..2]);
    assert!(
        read.light.sky[2..]
            .iter()
            .all(|s| *s == SectionLight::Uniform(15))
    );
    assert_eq!(read.light.block, chunk.light.block);
}

/// A finished chunk without light is lit again, and is not taken for a new one: the kernel
/// gives new animals to chunks below `light` only.
#[test]
fn a_finished_chunk_without_light_loads_at_light() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let path = path.to_str().unwrap();
    let storage = AnvilStorage::new(codec(VERSION));
    storage.open("orewyn:world", path, &overworld()).unwrap();
    let chunk = stone_chunk(&codec(VERSION), 0, 0);
    storage.save("orewyn:world", &[chunk]).unwrap();
    let loaded = storage
        .load("orewyn:world", &[ChunkPos { x: 0, z: 0 }])
        .unwrap();
    assert_eq!(loaded[0].as_ref().unwrap().status, Status::Light);
}

#[test]
fn a_spawn_point_that_is_set_in_a_dimension_comes_back_with_its_angle() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let path = path.to_str().unwrap();
    let nether = DimensionType {
        id: "minecraft:the_nether".into(),
        ..overworld()
    };
    let storage = AnvilStorage::new(codec(VERSION));
    for (world, dimension) in [("t:over", &overworld()), ("t:nether", &nether)] {
        storage.open(world, path, dimension).unwrap();
    }
    storage
        .world_ready("t:over", 1, Some((0, 64, 0)), &Preset::default())
        .unwrap();
    storage
        .keep_spawn("t:over", (4, 70, -4), [90.0, 15.0])
        .unwrap();
    storage
        .keep_spawn("t:nether", (8, 40, 8), [-45.0, -30.0])
        .unwrap();
    drop(storage);

    let storage = AnvilStorage::new(codec(VERSION));
    let over = storage.open("t:over", path, &overworld()).unwrap();
    assert_eq!(over.spawn, Some((4, 70, -4)));
    assert_eq!(
        over.spawn_rotation.map(f32::to_bits),
        [90.0, 15.0].map(f32::to_bits)
    );
    let other = storage.open("t:nether", path, &nether).unwrap();
    assert_eq!(other.spawn, Some((8, 40, 8)));
    let turned = other.spawn_rotation.map(f32::to_bits);
    assert_eq!(turned, [-45.0, -30.0].map(f32::to_bits));
}
