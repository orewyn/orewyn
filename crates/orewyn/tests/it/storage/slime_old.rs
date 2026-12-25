//! Maps of older Minecraft versions: the tool imports each world that
//! `cargo xtask reference-upgrades` recorded, without converting it. The map loads with the
//! blocks of vanilla's upgrade of that world, and with the block entities and entities that
//! the upgrade of the Anvil world itself gives, which `upgrade_reference*` holds to vanilla's.
//! The current tool writes Slime version 13, the one of Minecraft 1.21 version 12.

use std::collections::BTreeMap;
use std::path::Path;

use orewyn::storage::anvil::{ENTITIES_KEY, RegionFile};
use orewyn::wire::{Decode as _, Nbt, NbtCompound};
use orewyn_shared::world::{BlockPos, Chunk, ChunkPos, Status};

use super::slime_tool::{load_stored, sorted};
use crate::common::slime_tool::Tool;
use crate::storage::common::recordings;

/// How far from the origin, in chunks, a chunk is compared: the recording's blocks and
/// entities are all there.
const NEAR: i32 = 6;

/// The chunks near the origin of the overworld of the recorded `input` world.
fn positions(input: &Path) -> Vec<ChunkPos> {
    let mut out = Vec::new();
    for file in std::fs::read_dir(input.join("region")).unwrap() {
        let path = file.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let at: Vec<i32> = name.split('.').filter_map(|p| p.parse().ok()).collect();
        if path.metadata().unwrap().len() == 0 {
            continue;
        }
        let region = RegionFile::open(&path).unwrap();
        for (x, z) in region.chunks() {
            let pos = ChunkPos {
                x: at[0] * 32 + x,
                z: at[1] * 32 + z,
            };
            if (-NEAR..NEAR).contains(&pos.x) && (-NEAR..NEAR).contains(&pos.z) {
                out.push(pos);
            }
        }
    }
    out
}

/// The first block of the chunk that differs.
fn block(found: &Chunk, wanted: &Chunk) -> Option<String> {
    let (x0, z0) = (wanted.pos.x * 16, wanted.pos.z * 16);
    (-64..320)
        .flat_map(|y| (0..256).map(move |i| (x0 + i % 16, y, z0 + i / 16)))
        .find(|&(x, y, z)| found.block(x, y, z) != wanted.block(x, y, z))
        .map(|(x, y, z)| {
            let states = (found.block(x, y, z), wanted.block(x, y, z));
            format!("block states {states:?} at {x} {y} {z}")
        })
}

fn compound(nbt: &[u8]) -> NbtCompound {
    NbtCompound::decode(&mut &*nbt).unwrap()
}

/// The entities of a chunk, each as its NBT by id and UUID.
fn entities(c: &Chunk) -> BTreeMap<String, String> {
    let mut held = NbtCompound::new();
    if !c.opaque.is_empty() {
        held = compound(&c.opaque);
    }
    let others = match held.remove(ENTITIES_KEY) {
        Some(Nbt::List(l)) => l.into_items(),
        _ => Vec::new(),
    };
    let placed = c.placed.iter().flatten();
    placed
        .map(|e| Nbt::Compound(compound(&e.nbt)))
        .chain(others)
        .map(|e| {
            let Nbt::Compound(e) = e else {
                panic!("an entity is not a compound");
            };
            let key = format!("{:?} {:?}", e.get("id"), e.get("UUID"));
            (key, format!("{:?}", sorted(Nbt::Compound(e))))
        })
        .collect()
}

fn block_entities(c: &Chunk) -> BTreeMap<BlockPos, String> {
    let of = |nbt: &[u8]| format!("{:?}", sorted(Nbt::Compound(compound(nbt))));
    let all = c.block_entities.iter();
    all.map(|(pos, e)| (*pos, of(&e.nbt))).collect()
}

/// Says which keys of `found` and `wanted` differ, with the first pair.
fn differ<K: Ord + std::fmt::Debug>(
    found: &BTreeMap<K, String>,
    wanted: &BTreeMap<K, String>,
) -> Option<String> {
    wanted
        .keys()
        .chain(found.keys())
        .find(|k| found.get(k) != wanted.get(k))
        .map(|k| {
            format!(
                "{k:?}:\n  map     {:?}\n  vanilla {:?}",
                found.get(k),
                wanted.get(k)
            )
        })
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to);
        } else {
            std::fs::copy(entry.path(), to).unwrap();
        }
    }
}

/// The 1.21 tool's importer cannot read the entity files of this version.
const UNREADABLE_BY_VERSION_12: &str = "1.19.4";

#[test]
fn a_map_of_each_older_version_loads_with_vanillas_blocks() {
    let Some(tool) = Tool::find() else { return };
    for world in recordings::upgrades() {
        // The newest recording is of a release after the one that the tool is built for.
        if world.join("input/region").is_dir() {
            check(&tool, &world, &world.join("input"));
        }
    }
}

#[test]
fn a_version_12_map_of_each_older_version_loads_the_same() {
    let Some(tool) = Tool::version_12() else {
        return;
    };
    for world in recordings::upgrades() {
        let input = world.join("input");
        if !input.join("region").is_dir() || world.ends_with(UNREADABLE_BY_VERSION_12) {
            continue;
        }
        // That importer refuses a world with the folders of the other dimensions.
        let dir = tempfile::tempdir().unwrap();
        for part in ["region", "entities"] {
            copy(&input.join(part), &dir.path().join(part));
        }
        std::fs::copy(input.join("level.dat"), dir.path().join("level.dat")).unwrap();
        check(&tool, &world, dir.path());
    }
}

/// Imports `source`, the recorded `input` of `world`, with `tool` and checks what loads.
fn check(tool: &Tool, world: &Path, source: &Path) {
    let input = world.join("input");
    let dir = tempfile::tempdir().unwrap();
    let map = dir.path().join("old.slime");
    tool.run("import", source, &map);
    let positions = positions(&input);
    let found = load_stored("slime:storage", &map, &positions);
    // Loading locks a world and upgrades an old one, so copies are loaded.
    let expected = dir.path().join("expected");
    copy(&world.join("expected"), &expected);
    let wanted = load_stored("vanilla:anvil", &expected, &positions);
    let anvil = dir.path().join("anvil");
    copy(&input, &anvil);
    let same = load_stored("vanilla:anvil", &anvil, &positions);
    let mut wrong = Vec::new();
    let mut seen = 0;
    let mut kinds = 0;
    for (i, at) in positions.iter().enumerate() {
        let (Some(found), Some(wanted), Some(same)) = (&found[i], &wanted[i], &same[i]) else {
            let wanted = &wanted[i];
            let full = wanted.as_ref().is_some_and(|c| c.status == Status::Full);
            if full {
                wrong.push(format!("{at:?}: not in the map"));
            }
            continue;
        };
        seen += 1;
        let problems = [
            block(found, wanted),
            differ(&block_entities(found), &block_entities(same)),
            differ(&entities(found), &entities(same)),
        ];
        kinds += entities(same).len();
        let problems = problems.into_iter().flatten();
        wrong.extend(problems.map(|p| format!("{at:?}: {p}")));
    }
    assert!(
        wrong.is_empty(),
        "{}: {} problems in {seen} chunks, the first:\n{}",
        world.display(),
        wrong.len(),
        wrong[..wrong.len().min(10)].join("\n")
    );
    assert!(seen > 0, "{}: no chunk compared", world.display());
    eprintln!("{}: {seen} chunks, {kinds} entities", world.display());
}
