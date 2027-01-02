//! A world that vanilla saved opens with its time and its pending ticks, and what Orewyn
//! saves of it holds the same containers, items and time. The world comes from
//! `cargo xtask reference-world`; without it the test says so and passes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use orewyn::protocol::{Nbt, NbtCompound};
use orewyn::storage::anvil::{WorldFolder, read_gzip_nbt};

use crate::common::building::{sees, state, state_of};
use crate::common::holds::until_holds;
use crate::common::worlds::join;
use crate::recordings;
use crate::storage::common::canonical;
use crate::support::{config_at, copy_tree, start_config};

const OVERWORLD: &str = "minecraft:overworld";

/// Orewyn writes these as shorts and vanilla as ints (#3760): compared by value.
const FURNACE_TIMERS: [&str; 4] = [
    "lit_time_remaining",
    "lit_total_time",
    "cooking_time_spent",
    "cooking_total_time",
];

fn recording() -> Option<PathBuf> {
    let world =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1/reference-world");
    if world.join("level.dat").is_file() {
        return Some(world);
    }
    recordings::skip("no reference world (run `cargo xtask reference-world --accept-eula`)");
    None
}

fn list(value: Option<&Nbt>) -> &[Nbt] {
    match value {
        Some(Nbt::List(list)) => list.items(),
        _ => &[],
    }
}

fn compounds<'a>(from: &'a NbtCompound, key: &str) -> impl Iterator<Item = &'a NbtCompound> {
    list(from.get(key)).iter().filter_map(Nbt::as_compound)
}

fn widened(entity: &NbtCompound) -> NbtCompound {
    let mut out = canonical::compound(entity);
    for key in FURNACE_TIMERS {
        if let Some(&Nbt::Short(time)) = out.get(key) {
            out.insert(key, Nbt::Int(time.into()));
        }
    }
    out
}

/// The block entities of chunk 0, 0, by position.
fn block_entities(world: &Path) -> BTreeMap<String, NbtCompound> {
    let regions = WorldFolder::new(world).dimension(OVERWORLD, false).unwrap();
    let chunk = regions.read_nbt(0, 0).unwrap().expect("chunk 0, 0");
    compounds(&chunk, "block_entities")
        .map(|e| {
            let at = ["x", "y", "z"].map(|k| format!("{:?}", e.get(k)));
            (at.join(" "), widened(e))
        })
        .collect()
}

/// What each entity of chunk 0, 0 holds, by its type.
fn held_by_entities(world: &Path) -> BTreeMap<String, [Option<Nbt>; 2]> {
    let regions = WorldFolder::new(world).entities(OVERWORLD, false).unwrap();
    let chunk = regions
        .read_nbt(0, 0)
        .unwrap()
        .expect("entities of chunk 0, 0");
    compounds(&chunk, "Entities")
        .map(|e| {
            let held = ["Item", "equipment"].map(|k| e.get(k).map(canonical::canonical));
            let id = e.get("id").and_then(Nbt::as_str).unwrap_or_default();
            (id.to_owned(), held)
        })
        .collect()
}

/// The items of the one player, by slot: the order in a list does not count.
fn player_items(world: &Path) -> Vec<Vec<String>> {
    let dir = world.join("players/data");
    let file = std::fs::read_dir(dir).unwrap().next().unwrap().unwrap();
    let player = read_gzip_nbt(&file.path()).unwrap();
    let mut out: Vec<Vec<String>> = ["Inventory", "EnderItems"]
        .map(|key| {
            let items = list(player.get(key)).iter();
            let mut items: Vec<String> = items
                .map(|item| format!("{:?}", canonical::canonical(item)))
                .collect();
            items.sort();
            items
        })
        .to_vec();
    out.push(vec![format!(
        "{:?}",
        player.get("equipment").map(canonical::canonical)
    )]);
    out
}

fn day_time(world: &Path) -> i64 {
    let clocks = read_gzip_nbt(&world.join("data/minecraft/world_clocks.dat")).unwrap();
    let data = clocks.get("data").and_then(Nbt::as_compound).unwrap();
    let overworld = data.get(OVERWORLD).and_then(Nbt::as_compound).unwrap();
    match overworld.get("total_ticks") {
        Some(&Nbt::Long(ticks)) => ticks,
        other => panic!("no total_ticks: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_vanilla_world_keeps_its_ticks_time_containers_and_items() {
    let Some(reference) = recording() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    copy_tree(&reference, &world);
    let instance = start_config(&config_at(&world, "", [8, -60, 8])).await;
    // The name of the recording's player, so its saved data is the one that loads. The
    // position in it is not: vanilla names its dimension differently (#3761).
    let (mut client, _) = join(&instance, "Capture").await;

    until_holds(&mut client, |c| c.time().is_some()).await;
    let day = client.time().unwrap().1;
    assert!((13_000..14_000).contains(&day), "{day}");
    // Nothing next to the sand or the water changes: only their saved ticks move them.
    let fallen = [([2, -60, 12], state("sand")), ([2, -56, 12], state("air"))];
    sees(&mut client, &fallen).await;
    let flowed = [([11, -60, 12], state_of("water[level=1]"))];
    sees(&mut client, &flowed).await;

    drop(client);
    instance.shutdown().await;

    assert_eq!(block_entities(&world), block_entities(&reference));
    assert_eq!(held_by_entities(&world), held_by_entities(&reference));
    assert_eq!(player_items(&world), player_items(&reference));
    assert_eq!(day_time(&reference), 13_000);
    let saved = day_time(&world);
    assert!((13_000..14_000).contains(&saved), "{saved}");
}
