//! A read-only open, as a template is read: the files stay as they were.
#![allow(missing_docs, clippy::unwrap_used, reason = "a test file")]

use orewyn::model::world_storage::WorldStorage;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use std::sync::Arc;

use orewyn::storage::anvil::{AnvilStorage, ChunkCodec, Registries};
use orewyn::storage::{Polar, WholeWorld};
use orewyn_shared::world::provider::WorldUpgrader;
use orewyn_shared::world::{
    BiomeRegistry, BlockRegistry, Chunk, ChunkPos, Dimension, DimensionType, Status,
};

const REPORT: &str = r#"{
  "minecraft:air": {"states": [{"id": 0, "default": true}]},
  "minecraft:stone": {"states": [{"id": 1, "default": true}]}
}"#;

fn storage() -> AnvilStorage {
    AnvilStorage::new(ChunkCodec {
        registries: Registries {
            blocks: BlockRegistry::from_report(REPORT).unwrap(),
            biomes: BiomeRegistry::new(vec!["minecraft:plains".into()]),
        },
        dimension: Dimension::OVERWORLD,
        data_version: 5141,
    })
}

/// Nothing here is old, so nothing is upgraded.
struct NoUpgrade;

impl WorldUpgrader for NoUpgrade {
    fn upgrade(&self, kind: &str, _: i32, _: &[u8]) -> Result<Vec<u8>, String> {
        Err(format!("unexpected upgrade of a {kind}"))
    }
}

fn polar() -> WholeWorld<Polar> {
    let blocks = BlockRegistry::from_report(REPORT).unwrap();
    let biomes = BiomeRegistry::new(vec!["minecraft:plains".into()]);
    WholeWorld::new(Polar::new(blocks, biomes, 5141, Arc::new(NoUpgrade)))
}

fn chunk(x: i32, z: i32) -> Chunk {
    let registries = Registries {
        blocks: BlockRegistry::from_report(REPORT).unwrap(),
        biomes: BiomeRegistry::new(vec!["minecraft:plains".into()]),
    };
    let formats = registries.formats();
    let mut c = Chunk::empty(ChunkPos { x, z }, Dimension::OVERWORLD, formats, 0, 0);
    c.status = Status::Full;
    c.set_block(x * 16, -64, z * 16, 1);
    c
}

fn overworld() -> DimensionType {
    DimensionType::from_json(
        DimensionType::OVERWORLD,
        r#"{"min_y": -64, "height": 384, "logical_height": 384,
            "has_skylight": true, "has_ceiling": false, "ambient_light": 0.0}"#,
    )
    .unwrap()
}

fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(files(&path));
        } else {
            out.insert(path.clone(), std::fs::read(&path).unwrap());
        }
    }
    out
}

fn set_read_only(dir: &Path, read_only: bool) {
    for path in files(dir).keys() {
        let mut p = std::fs::metadata(path).unwrap().permissions();
        p.set_readonly(read_only);
        std::fs::set_permissions(path, p).unwrap();
    }
}

#[test]
fn a_read_only_open_lists_and_loads_chunks_and_changes_no_byte() {
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("arena");
    let path = world.to_str().unwrap();
    let writer = storage();
    writer.open("t:a", path, &overworld()).unwrap();
    writer
        .world_ready(
            "t:a",
            7,
            Some((1, 2, 3)),
            &orewyn_shared::world::Preset::Normal,
        )
        .unwrap();
    writer.save("t:a", &[chunk(0, 0), chunk(-1, 40)]).unwrap();
    writer.close("t:a").unwrap();
    let before = files(&world);
    set_read_only(&world, true);

    let reader = storage();
    let meta = reader.open_read_only("t:a", path, &overworld()).unwrap();
    assert_eq!((meta.seed, meta.spawn), (Some(7), Some((1, 2, 3))));
    let mut stored = reader.chunks("t:a").unwrap();
    stored.sort();
    assert_eq!(stored, [ChunkPos { x: -1, z: 40 }, ChunkPos { x: 0, z: 0 }]);
    let loaded = reader.load("t:a", &[ChunkPos { x: 0, z: 0 }]).unwrap();
    assert_eq!(loaded[0].as_ref().unwrap().block(0, -64, 0), Some(1));
    assert!(reader.save("t:a", &[chunk(0, 0)]).is_err());
    assert!(
        reader
            .world_ready("t:a", 1, None, &orewyn_shared::world::Preset::Normal)
            .is_err()
    );
    reader.close("t:a").unwrap();
    set_read_only(&world, false);
    assert_eq!(files(&world), before);
}

#[test]
fn a_folder_that_is_not_a_world_is_refused_and_not_created() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("none");
    let why = storage()
        .open_read_only("t:a", missing.to_str().unwrap(), &overworld())
        .unwrap_err();
    assert!(why.contains("not a world"), "{why}");
    assert!(!missing.exists());
}

#[test]
fn a_whole_world_file_opens_read_only_and_refuses_writes() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("arena.polar");
    let path = file.to_str().unwrap();
    let writer = polar();
    writer.open("t:a", path, &overworld()).unwrap();
    writer.save("t:a", &[chunk(0, 0)]).unwrap();
    writer.close("t:a").unwrap();
    let before = std::fs::read(&file).unwrap();

    let reader = polar();
    reader.open_read_only("t:a", path, &overworld()).unwrap();
    let loaded = reader.load("t:a", &[ChunkPos { x: 0, z: 0 }]).unwrap();
    assert_eq!(loaded[0].as_ref().unwrap().block(0, -64, 0), Some(1));
    assert!(reader.save("t:a", &[chunk(1, 1)]).is_err());
    assert!(
        reader
            .world_ready("t:a", 1, None, &orewyn_shared::world::Preset::Normal)
            .is_err()
    );
    reader.close("t:a").unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), before);

    let missing = dir.path().join("none.polar");
    let opened = polar().open_read_only("t:a", missing.to_str().unwrap(), &overworld());
    assert!(opened.is_err());
    assert!(!missing.exists());
}
