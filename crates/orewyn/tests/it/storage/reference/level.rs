//! `level.dat`: vanilla splits the upgraded compound over saved data files, so each
//! part is compared with the file it moves to.

use std::path::Path;

use crate::storage::common::recordings;

use orewyn::protocol::{Nbt, NbtCompound};
use orewyn::storage::anvil::read_gzip_nbt;
use orewyn::storage::upgrade::VanillaUpgrade;
use orewyn_shared::world::provider::UPGRADE_LEVEL;

use super::{diff, report};

/// The keys of the upgraded `Data` that vanilla moves to a file of its own.
const MOVED: [(&str, &str); 5] = [
    ("game_rules", "game_rules"),
    ("weather_data", "weather"),
    ("world_gen_settings", "world_gen_settings"),
    ("world_clocks", "world_clocks"),
    ("scheduled_events", "scheduled_events"),
];
/// Keys that the old server's player, the running server or the time of the run decide.
/// Vanilla also writes its own list of data packs and adds `version_history`.
const IGNORED: [&str; 8] = [
    "Version",
    "Player",
    "singleplayer_uuid",
    "LastPlayed",
    "Time",
    "DataPacks",
    "version_history",
    "DataVersion",
];
/// Saved data that counts ticks, which the run changes, and `paused`, which vanilla
/// leaves out when false.
const TICKS: [&str; 4] = ["total_ticks", "paused", "rain_time", "thunder_time"];

fn child(c: &NbtCompound, key: &str) -> NbtCompound {
    c.get(key)
        .and_then(Nbt::as_compound)
        .cloned()
        .unwrap_or_default()
}

/// Every value that the upgrade has is in vanilla's file and equal. Vanilla's server
/// adds the defaults of everything else when it saves.
fn subset(path: &str, ours: &NbtCompound, vanillas: &NbtCompound, out: &mut Vec<String>) {
    for (key, value) in ours.iter().filter(|(k, _)| !TICKS.contains(k)) {
        let path = format!("{path}.{key}");
        // Before 1.19 the generators held a copy of the seed. No fixer removes it;
        // vanilla drops it when it saves the settings again, and orewyn keeps it.
        if key == "seed" && path.contains(".generator.") {
            continue;
        }
        match (value, vanillas.get(key)) {
            (Nbt::Compound(a), Some(Nbt::Compound(b))) => subset(&path, a, b, out),
            (_, Some(want)) => diff::compare(&path, value, want, out),
            (_, None) => out.push(format!("{path}: ours {value:?}, vanilla has none")),
        }
    }
}

fn compare(world: &Path, out: &mut Vec<String>) {
    let mut ours = read_gzip_nbt(&world.join("input/level.dat")).unwrap();
    let want = child(
        &read_gzip_nbt(&world.join("forced/level.dat")).unwrap(),
        "Data",
    );
    let from = super::version_of(&child(&ours, "Data"));
    VanillaUpgrade::new(super::version_of(&want))
        .upgrade_nbt(UPGRADE_LEVEL, from, &mut ours)
        .unwrap();
    let data = child(&ours, "Data");
    for (key, value) in want.iter().filter(|(k, _)| !IGNORED.contains(k)) {
        match data.get(key) {
            Some(x) => diff::compare(&format!("level.Data.{key}"), x, value, out),
            None => out.push(format!("level.Data.{key}: missing, vanilla's {value:?}")),
        }
    }
    for (key, file) in MOVED {
        let path = world.join(format!("forced/data/minecraft/{file}.dat"));
        if path.is_file() {
            let want = child(&read_gzip_nbt(&path).unwrap(), "data");
            subset(&format!("{file}.dat"), &child(&data, key), &want, out);
        }
    }
}

#[test]
fn upgraded_level_dat_equals_vanillas() {
    for world in recordings::upgrades() {
        let mut out = Vec::new();
        compare(&world, &mut out);
        report(&world, &out);
    }
}
