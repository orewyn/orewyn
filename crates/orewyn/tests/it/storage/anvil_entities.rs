//! Entity files beside the terrain: what a load and a save leave of them, and what an older
//! one becomes.
#![allow(missing_docs, clippy::unwrap_used, reason = "a test file")]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use orewyn::storage::anvil::{AnvilStorage, Compression, Upgrade, WorldFolder};
use orewyn::storage::upgrade::VanillaUpgrade;
use orewyn::wire::{Nbt, NbtCompound, NbtList};
use orewyn_shared::world::provider::WorldStorage;
use orewyn_shared::world::{ChunkPos, Preset};

use crate::storage::anvil_storage::{VERSION, codec, overworld, stone_chunk};

const WORLD: &str = "orewyn:world";
const OVERWORLD: &str = "minecraft:overworld";
/// 1.18.2, whose mobs keep their hands in `HandItems`.
const OLD: i32 = 2975;
pub(super) const HERE: ChunkPos = ChunkPos { x: 0, z: 0 };

pub(super) fn open(path: &Path) -> AnvilStorage {
    let upgrade = Upgrade::new(Arc::new(VanillaUpgrade::new(VERSION)), true);
    let storage = AnvilStorage::new(codec(VERSION)).with_upgrade(upgrade);
    storage
        .open(WORLD, path.to_str().unwrap(), &overworld())
        .unwrap();
    storage
}

fn entity_file(path: &Path) -> PathBuf {
    let dimension = WorldFolder::new(path).dimension_dir(OVERWORLD).unwrap();
    dimension.join("entities/r.0.0.mca")
}

pub(super) fn stored(path: &Path) -> Option<NbtCompound> {
    let mut regions = WorldFolder::new(path).entities(OVERWORLD, false).unwrap();
    regions.read_nbt(HERE.x, HERE.z).unwrap()
}

/// A world with one saved chunk and `entry` as its entity chunk.
pub(super) fn world(entry: &NbtCompound) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let storage = open(dir.path());
    storage
        .world_ready(WORLD, 1, None, &Preset::default())
        .unwrap();
    let chunk = stone_chunk(&codec(VERSION), HERE.x, HERE.z);
    storage.save(WORLD, &[chunk]).unwrap();
    let mut bytes = Vec::new();
    entry.encode_named("", &mut bytes);
    WorldFolder::new(dir.path())
        .entities(OVERWORLD, true)
        .unwrap()
        .write_chunk(HERE.x, HERE.z, &bytes, Compression::Zlib, 0)
        .unwrap();
    dir
}

pub(super) fn load_and_save(path: &Path) {
    let storage = open(path);
    let chunk = storage.load(WORLD, &[HERE]).unwrap().remove(0).unwrap();
    storage.save(WORLD, &[chunk]).unwrap();
}

fn list(items: Vec<Nbt>) -> Nbt {
    Nbt::List(NbtList::new(items).unwrap())
}

/// An entity chunk in another key order than orewyn's, with keys that orewyn does not know.
pub(super) fn entry(version: i32, entity: NbtCompound) -> NbtCompound {
    NbtCompound::new()
        .with("Position", Nbt::IntArray(vec![HERE.x, HERE.z]))
        .with("Entities", list(vec![Nbt::Compound(entity)]))
        .with("DataVersion", Nbt::Int(version))
        .with("mod:root", Nbt::Byte(1))
}

fn unknown() -> NbtCompound {
    NbtCompound::new()
        .with("mod:field", Nbt::String("kept".into()))
        .with("id", Nbt::String("mod:thing".into()))
}

#[test]
fn an_entity_file_that_nothing_changed_keeps_its_bytes() {
    let dir = world(&entry(VERSION, unknown()));
    let before = std::fs::read(entity_file(dir.path())).unwrap();
    load_and_save(dir.path());
    assert_eq!(std::fs::read(entity_file(dir.path())).unwrap(), before);
}

#[test]
fn an_older_entity_chunk_is_upgraded_as_it_loads_and_kept_in_the_backup() {
    let id = |name: &str| Nbt::Compound(NbtCompound::new().with("id", Nbt::String(name.into())));
    let zombie = NbtCompound::new()
        .with("id", Nbt::String("minecraft:zombie".into()))
        .with(
            "HandItems",
            list(vec![id("minecraft:stick"), id("minecraft:bone")]),
        );
    let dir = world(&entry(OLD, zombie));
    let before = std::fs::read(entity_file(dir.path())).unwrap();
    load_and_save(dir.path());

    let now = stored(dir.path()).unwrap();
    assert_eq!(now.get("DataVersion"), Some(&Nbt::Int(VERSION)));
    assert_eq!(now.get("mod:root"), Some(&Nbt::Byte(1)));
    let Some(Nbt::List(entities)) = now.get("Entities") else {
        panic!("no entities: {now:?}");
    };
    let zombie = entities.items()[0].as_compound().unwrap();
    assert!(zombie.get("HandItems").is_none(), "{zombie:?}");
    assert!(zombie.get("equipment").is_some(), "{zombie:?}");
    let relative = "upgrade-backup/2975/dimensions/minecraft/overworld/entities/r.0.0.mca";
    assert_eq!(std::fs::read(dir.path().join(relative)).unwrap(), before);
}

/// Over 1 MiB that does not compress, so the chunk goes to a `.mcc` file.
fn oversized() -> NbtCompound {
    let mut x = 1u32;
    let noise = (0..1_200_000).map(|_| {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x.to_le_bytes()[0].cast_signed()
    });
    unknown().with("mod:big", Nbt::ByteArray(noise.collect()))
}

#[test]
fn the_backup_of_a_region_file_holds_its_mcc_files() {
    let dir = world(&entry(OLD, oversized()));
    let region = entity_file(dir.path());
    let external = region.with_file_name("c.0.0.mcc");
    let before = [&region, &external].map(|f| std::fs::read(f).unwrap());
    load_and_save(dir.path());

    let kept = dir
        .path()
        .join("upgrade-backup/2975/dimensions/minecraft/overworld/entities");
    let after = ["r.0.0.mca", "c.0.0.mcc"].map(|f| std::fs::read(kept.join(f)).unwrap());
    assert!(after == before, "the backup differs from the original");
}

#[test]
fn a_full_upgrade_upgrades_the_entity_files() {
    let dir = world(&entry(OLD, unknown()));
    let storage = AnvilStorage::new(codec(VERSION))
        .with_upgrade(Upgrade::new(Arc::new(VanillaUpgrade::new(VERSION)), true));
    let (jobs, _lock) = storage.upgrade_jobs(dir.path().to_str().unwrap()).unwrap();
    let upgraded: usize = jobs.iter().map(|job| job.run().unwrap().upgraded).sum();
    assert_eq!(upgraded, 1);
    let now = stored(dir.path()).unwrap();
    assert_eq!(now.get("DataVersion"), Some(&Nbt::Int(VERSION)));
}

#[test]
fn a_chunk_whose_last_entity_is_gone_leaves_no_entity_chunk() {
    let state = NbtCompound::new().with("Name", Nbt::String("minecraft:stone".into()));
    let falling = NbtCompound::new()
        .with("id", Nbt::String("minecraft:falling_block".into()))
        .with("BlockState", Nbt::Compound(state))
        .with(
            "Pos",
            list(vec![Nbt::Double(1.0), Nbt::Double(2.0), Nbt::Double(3.0)]),
        );
    let dir = world(&entry(VERSION, falling));
    let storage = open(dir.path());
    let mut chunk = storage.load(WORLD, &[HERE]).unwrap().remove(0).unwrap();
    assert!(
        chunk
            .falling
            .replace(Vec::new())
            .is_some_and(|f| f.len() == 1)
    );
    storage.save(WORLD, &[chunk]).unwrap();
    assert_eq!(stored(dir.path()), None);
}

/// 1.17, which wrote the first entity files and is older than what orewyn upgrades.
const TOO_OLD: i32 = 2730;

#[test]
fn an_entity_chunk_from_before_1_18_stays_as_it_is() {
    let dir = world(&entry(TOO_OLD, unknown()));
    let before = std::fs::read(entity_file(dir.path())).unwrap();
    let storage = open(dir.path());
    let mut chunk = storage.load(WORLD, &[HERE]).unwrap().remove(0).unwrap();
    // A block fell through the chunk and landed: its list must not replace the old one.
    chunk.falling = Some(Vec::new());
    storage.save(WORLD, &[chunk]).unwrap();
    let (jobs, _lock) = storage.upgrade_jobs(dir.path().to_str().unwrap()).unwrap();
    for job in jobs {
        job.run().unwrap();
    }
    assert_eq!(std::fs::read(entity_file(dir.path())).unwrap(), before);
}
