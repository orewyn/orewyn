//! `gamerule`: the rules of a world are asked and set, saved in `game_rules.dat`, and change
//! what a client observes (milestone 0.5.2). The rules of blocks and fluids are tested in
//! `orewyn-vanilla`, those of portals beside the portals.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{assert_blocks, joined, start, state, world};
use common::inventory::wear_elytra;
use common::logs;
use common::movement::{setbacks, teleport, walk, walk_until};
use common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::storage::anvil::WorldFolder;
use orewyn::tools::testclient::TestClient;
use orewyn_shared::world::game_rules::{KEEP_INVENTORY, RANDOM_TICK_SPEED};

/// Runs a console line, lets the client hear what follows, and says whether it was answered.
async fn answers(instance: &Instance, client: &mut TestClient, line: &str, answer: &str) -> bool {
    let from = logs::lines().len();
    instance.command(line);
    seen(client, 400).await;
    logs::has_line_since(from, &[answer])
}

#[tokio::test]
async fn a_rule_is_asked_set_refused_and_saved() {
    let dir = tempfile::tempdir().unwrap();
    let extra = world("creative", 0.5, Some(dir.path()));
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for (line, answer) in [
        (
            "gamerule keep_inventory",
            "minecraft:keep_inventory is currently set to: false",
        ),
        (
            "gamerule keep_inventory true",
            "minecraft:keep_inventory is now set to: true",
        ),
        (
            "gamerule minecraft:random_tick_speed 7",
            "random_tick_speed is now set to: 7",
        ),
        ("gamerule keep_inventory 3", "Invalid boolean"),
        (
            "gamerule max_snow_accumulation_height 9",
            "9 is out of range",
        ),
        ("gamerule daylight true", "Unknown game rule: daylight"),
    ] {
        assert!(answers(&instance, &mut ann, line, answer).await, "{line}");
    }
    drop(ann);
    instance.shutdown().await;
    let saved = WorldFolder::new(dir.path())
        .read_game_rules()
        .unwrap()
        .unwrap();
    assert!(saved.bool(KEEP_INVENTORY));
    assert_eq!(saved.int(RANDOM_TICK_SPEED), 7);
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let kept = "keep_inventory is currently set to: true";
    assert!(answers(&instance, &mut ann, "gamerule keep_inventory", kept).await);
    instance.shutdown().await;
}

#[tokio::test]
async fn advance_time_stops_the_day_and_max_block_modifications_limits_fill() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("gamerule advance_time false");
    seen(&mut ann, 1200).await;
    let (game, day) = ann.time().unwrap();
    seen(&mut ann, 1500).await;
    let (later, same) = ann.time().unwrap();
    assert!(later > game && same == day, "{game} {later} {day} {same}");

    instance.command("gamerule max_block_modifications 4");
    let refused = "maximum 4, but specified 8";
    assert!(answers(&instance, &mut ann, "fill 2 63 2 3 64 3 stone", refused).await);
    assert_blocks(&ann, &[([2, 63, 2], state("air"))]);
    instance.shutdown().await;
}

/// Jumps 25 blocks in one move, high above the ground, and says whether it was set back.
async fn jumps_far(client: &mut TestClient, x: &mut f64) -> bool {
    let to = *x + 25.0;
    let got = walk(client, &[[to, 100.0, 0.5]]).await;
    let back = !setbacks(client, &got).await.is_empty();
    if !back {
        *x = to;
    }
    back
}

#[tokio::test]
async fn the_movement_checks_can_be_turned_off() {
    let extra = format!(
        "{}physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\n",
        world("survival", 0.5, None)
    );
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("tp Ann 0.5 100 0.5");
    let got = walk_until(&mut ann, &[], teleport).await;
    setbacks(&mut ann, &got).await;
    let mut x = 0.5;
    assert!(jumps_far(&mut ann, &mut x).await);
    instance.command("gamerule player_movement_check false");
    seen(&mut ann, 400).await;
    assert!(!jumps_far(&mut ann, &mut x).await);

    // Gliding has a rule of its own.
    wear_elytra(&instance, &mut ann, "Ann").await;
    ann.glide().await.unwrap();
    seen(&mut ann, 400).await;
    assert!(jumps_far(&mut ann, &mut x).await);
    instance.command("gamerule elytra_movement_check false");
    seen(&mut ann, 400).await;
    ann.glide().await.unwrap();
    assert!(!jumps_far(&mut ann, &mut x).await);
    instance.shutdown().await;
}
