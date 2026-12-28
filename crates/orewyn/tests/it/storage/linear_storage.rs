//! A world round-trips from Anvil through Linear and back without a changed block, entity or
//! point of interest.

use std::path::Path;

use orewyn::model::world_storage::WorldStorage;
use orewyn::protocol::{Nbt, NbtCompound, NbtList};
use orewyn::storage::anvil::{
    AnvilStorage, Compression, LinearRegion, RegionFile, RegionFormat, Regions, WorldFolder,
};
use orewyn::storage::convert;
use orewyn_shared::world::{Chunk, ChunkPos, DimensionType};

use crate::storage::anvil_helpers::{VERSION, codec, overworld, stone_chunk};

const WORLD: &str = "orewyn:world";
const CHUNKS: [(i32, i32); 3] = [(0, 0), (-1, 3), (40, -33)];

fn open(format: RegionFormat, path: &str) -> AnvilStorage {
    let storage = AnvilStorage::new(codec(VERSION)).with_region_format(format);
    storage.open(WORLD, path, &overworld()).unwrap();
    storage
}

/// The stored entity and POI entries of the chunks.
fn sidecars(path: &str) -> Vec<Option<NbtCompound>> {
    let folder = WorldFolder::new(path);
    let id = DimensionType::OVERWORLD;
    [folder.entities(id, false), folder.poi(id, false)]
        .into_iter()
        .flat_map(|regions| {
            let mut regions: Regions = regions.unwrap();
            CHUNKS.map(|(x, z)| regions.read_nbt(x, z).unwrap())
        })
        .collect()
}

fn blocks(storage: &AnvilStorage) -> Vec<Option<Chunk>> {
    let at = CHUNKS.map(|(x, z)| ChunkPos { x, z });
    storage.load(WORLD, &at).unwrap()
}

/// Writes an entity and a POI entry for each chunk of `at` into the world at `path`.
pub(super) fn write_sidecars(path: &Path, at: &[(i32, i32)]) {
    let folder = WorldFolder::new(path);
    let id = DimensionType::OVERWORLD;
    let entity = NbtCompound::new().with("id", Nbt::String("minecraft:pig".into()));
    let section = NbtCompound::new().with("Valid", Nbt::Byte(1));
    let parts = [
        (
            folder.entities(id, true),
            "Entities",
            Nbt::List(NbtList::new(vec![Nbt::Compound(entity)]).unwrap()),
        ),
        (folder.poi(id, true), "Sections", Nbt::Compound(section)),
    ];
    for (regions, key, value) in parts {
        let mut regions = regions.unwrap();
        for &(x, z) in at {
            let mut entry = NbtCompound::new()
                .with("DataVersion", Nbt::Int(VERSION))
                .with(key, value.clone());
            if key == "Entities" {
                entry.insert("Position", Nbt::IntArray(vec![x, z]));
            }
            let mut bytes = Vec::new();
            entry.encode_named("", &mut bytes);
            regions
                .write_chunk(x, z, &bytes, Compression::Zlib, 1)
                .unwrap();
        }
    }
}

#[test]
fn a_world_round_trips_through_linear() {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name).to_str().unwrap().to_owned();
    let (first, linear, last) = (path("first"), path("linear"), path("last"));
    let source = open(RegionFile::FORMAT, &first);
    let chunks: Vec<Chunk> = CHUNKS
        .iter()
        .map(|&(x, z)| stone_chunk(&codec(VERSION), x, z))
        .collect();
    source.save(WORLD, &chunks).unwrap();
    write_sidecars(Path::new(&first), &CHUNKS);

    let middle = open(LinearRegion::FORMAT, &linear);
    assert_eq!(convert(&source, &middle, WORLD, |_| {}).unwrap().written, 3);
    let region = WorldFolder::new(&linear)
        .dimension_dir(DimensionType::OVERWORLD)
        .unwrap()
        .join("region");
    assert!(region.join("r.0.0.linear").exists() && !region.join("r.0.0.mca").exists());

    let target = open(RegionFile::FORMAT, &last);
    assert_eq!(convert(&middle, &target, WORLD, |_| {}).unwrap().written, 3);
    let seen = blocks(&source);
    assert!(seen.iter().all(Option::is_some));
    assert_eq!(blocks(&middle), seen);
    assert_eq!(blocks(&target), seen);
    let kept = sidecars(&first);
    assert!(kept.iter().all(Option::is_some));
    assert_eq!(sidecars(&linear), kept);
    assert_eq!(sidecars(&last), kept);
}

#[test]
fn a_world_of_the_other_format_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let path = path.to_str().unwrap();
    open(RegionFile::FORMAT, path)
        .save(WORLD, &[stone_chunk(&codec(VERSION), 0, 0)])
        .unwrap();
    let err = AnvilStorage::new(codec(VERSION))
        .with_region_format(LinearRegion::FORMAT)
        .open(WORLD, path, &overworld())
        .unwrap_err();
    assert!(
        err.contains(".mca") && err.contains("orewyn convert"),
        "{err}"
    );
}
