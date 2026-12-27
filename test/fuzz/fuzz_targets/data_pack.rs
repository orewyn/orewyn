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

// The first byte says which file of the pack the rest is.
fuzz_target!(|data: &[u8]| {
    let Some((&kind, rest)) = data.split_first() else {
        return;
    };
    let world = scratch("data-pack");
    let folder = "datapacks/folder/data/fuzz";
    put(&world, "datapacks/folder/pack.mcmeta", META);
    put(&world, &format!("{folder}/test_instance/t.json"), INSTANCE);
    let file = match kind % 8 {
        0 => "function/f.mcfunction",
        1 => "tags/function/g.json",
        2 => "test_instance/t.json",
        3 => "test_environment/e.json",
        4 => "structure/s.nbt",
        5 => {
            put(&world, "datapacks/folder/pack.mcmeta", rest);
            return data_packs(&world, "fuzz:t", "fuzz:s");
        }
        6 => {
            put(&world, "level.dat", rest);
            return data_packs(&world, "fuzz:t", "fuzz:s");
        }
        _ => {
            put(&world, "datapacks/fuzz.zip", rest);
            return data_packs(&world, "fuzz:t", "fuzz:s");
        }
    };
    put(&world, &format!("{folder}/{file}"), rest);
    data_packs(&world, "fuzz:t", "fuzz:s");
});
