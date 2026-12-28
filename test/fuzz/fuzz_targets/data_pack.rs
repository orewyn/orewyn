//! Data packs, as a folder and as a zip: functions, function tags, test instances, test
//! environments, structures, `pack.mcmeta` and `level.dat`. Any bytes are read or left out,
//! never a panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::instance::fuzz::data_packs;
use orewyn_fuzz::{put, scratch};

const META: &[u8] = br#"{"pack": {"description": "fuzz"}}"#;

const INSTANCE: &[u8] = br#"{"type": "minecraft:block_based", "environment": "fuzz:e",
    "structure": "fuzz:s", "max_ticks": 1}"#;

const INSTANCE_FILE: &str = "datapacks/folder/data/fuzz/test_instance/t.json";

const FILES: [&str; 8] = [
    "datapacks/folder/data/fuzz/function/f.mcfunction",
    "datapacks/folder/data/fuzz/tags/function/g.json",
    INSTANCE_FILE,
    "datapacks/folder/data/fuzz/test_environment/e.json",
    "datapacks/folder/data/fuzz/structure/s.nbt",
    "datapacks/folder/pack.mcmeta",
    "level.dat",
    "datapacks/fuzz.zip",
];

// The first byte says which file of the pack the rest is.
fuzz_target!(|data: &[u8]| {
    let Some((&kind, rest)) = data.split_first() else {
        return;
    };
    let world = scratch("data-pack");
    put(&world, "datapacks/folder/pack.mcmeta", META);
    put(&world, INSTANCE_FILE, INSTANCE);
    put(&world, FILES[usize::from(kind) % FILES.len()], rest);
    data_packs(&world, "fuzz:t", "fuzz:s");
});
