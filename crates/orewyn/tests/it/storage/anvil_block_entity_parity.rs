//! The block entities that orewyn's decoration fills against the ones in the reference chunks of
//! the `features` set (`cargo xtask reference-chunks --set features`). Without a recording the
//! test says so and passes. It takes the targets whose reference chunk holds a block entity and
//! does not depend on the load order; `OREWYN_PARITY_ALL=1` takes every one of them.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    reason = "a test file"
)]

use crate::storage::common::recordings;
use crate::storage::parity;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use orewyn::protocol::{Nbt, NbtCompound, NbtList};
use orewyn::storage::anvil::{WorldFolder, block_entity_nbt};
use orewyn::vanilla::worldgen::features::FeatureWorld;
use orewyn::vanilla::worldgen::stem::Stem;
use orewyn_shared::world::Chunk;
use parity::{Case, case, read_json, vanilla_dir};

/// The chunks of each seed that the default run compares.
const SAMPLE: usize = 2;

/// A value with the entries of its compounds by name, so that their order does not count.
fn sorted(tag: &Nbt) -> Nbt {
    match tag {
        Nbt::Compound(c) => {
            let entries: BTreeMap<&str, &Nbt> = c.iter().collect();
            let mut out = NbtCompound::new();
            for (name, value) in entries {
                out.insert(name, sorted(value));
            }
            Nbt::Compound(out)
        }
        Nbt::List(list) => {
            let items = list.items().iter().map(sorted).collect();
            Nbt::List(NbtList::new(items).unwrap())
        }
        other => other.clone(),
    }
}

/// A stored block entity, with its entries by name.
pub fn entity(nbt: &[u8]) -> Nbt {
    let compound = NbtCompound::decode_stored(&mut &*nbt).unwrap();
    sorted(&Nbt::Compound(compound))
}

#[derive(Default)]
struct Tally {
    compared: usize,
    /// Block entities at a position whose block differs: the features check reports those.
    other_block: usize,
    wrong: Vec<String>,
}

fn compare_seed(case: &Case, dir: &Path, recording: &Path, limit: usize, tally: &mut Tally) {
    let manifest = read_json(&recording.join("manifest.json"));
    let seed = manifest["seed"].as_i64().unwrap();
    let skip = manifest["order_dependent_blocks"].as_array().unwrap();
    let mut world = FeatureWorld::for_stem(dir, case.stem, seed).unwrap();
    let mut regions = WorldFolder::new(recording)
        .dimension(case.stem.dimension_type, false)
        .unwrap();
    let mut done = 0;
    for target in manifest["targets"].as_array().unwrap() {
        if done >= limit {
            break;
        }
        if skip.contains(target) {
            continue;
        }
        let x = target[0].as_i64().unwrap() as i32;
        let z = target[1].as_i64().unwrap() as i32;
        let nbt = regions.read_nbt(x, z).unwrap().unwrap();
        let want = case.codec.decode(&nbt).unwrap();
        if want.block_entities.is_empty() {
            continue;
        }
        done += 1;
        world.generate(x, z).unwrap();
        compare_chunk(case, seed, &world, &want, tally);
        world.retain_near((x, z));
    }
}

fn compare_chunk(case: &Case, seed: i64, world: &FeatureWorld, want: &Chunk, tally: &mut Tally) {
    let data = world.region().chunk((want.pos.x, want.pos.z)).unwrap();
    let mut got: BTreeMap<[i32; 3], Nbt> = data
        .block_entities()
        .map(|(pos, data)| (pos, entity(&block_entity_nbt(data))))
        .collect();
    let wanted: BTreeMap<[i32; 3], Nbt> = want
        .block_entities
        .values()
        .map(|e| ([e.pos.x, e.pos.y, e.pos.z], entity(&e.nbt)))
        .collect();
    let positions: BTreeSet<[i32; 3]> = got.keys().chain(wanted.keys()).copied().collect();
    for pos in positions {
        let [x, y, z] = pos;
        let mine = case.name_of(world.state(x, y, z));
        if mine != case.name_of(want.block(x, y, z).unwrap()) {
            tally.other_block += 1;
            continue;
        }
        tally.compared += 1;
        let (got, want) = (got.remove(&pos), wanted.get(&pos));
        if got.as_ref() != want {
            tally
                .wrong
                .push(format!("seed {seed} {pos:?}: mine {got:?} want {want:?}"));
        }
    }
}

fn check(stem: Stem) {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let case = case(&dir, stem, "features");
    let Ok(seeds) = std::fs::read_dir(&case.recordings) else {
        recordings::skip(&format!(
            "no {name} features reference (run `cargo xtask reference-chunks --accept-eula --set features --dimension {name}`)",
            name = case.name
        ));
        return;
    };
    let limit = if std::env::var_os("OREWYN_PARITY_ALL").is_some() {
        usize::MAX
    } else {
        SAMPLE
    };
    let mut tally = Tally::default();
    for seed_dir in seeds.flatten() {
        compare_seed(&case, &dir, &seed_dir.path(), limit, &mut tally);
    }
    for line in tally.wrong.iter().take(20) {
        eprintln!("{line}");
    }
    eprintln!(
        "{}: {} block entities compared, {} differ, {} at a block that differs",
        case.name,
        tally.compared,
        tally.wrong.len(),
        tally.other_block
    );
    assert!(tally.wrong.is_empty());
}

#[test]
fn overworld_block_entities_match_the_reference_chunks() {
    check(Stem::OVERWORLD);
}

#[test]
fn nether_block_entities_match_the_reference_chunks() {
    check(Stem::NETHER);
}

#[test]
fn end_block_entities_match_the_reference_chunks() {
    check(Stem::END);
}
