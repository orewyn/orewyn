//! Beds, respawn anchors and sleeping, as a client sees them (issue #257).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;
use common::building::{joined, start, world};
use common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Other, Seen, TestClient};

/// The head of the bed that `bed` lays, a step east of the player's spawn.
const HEAD: [i32; 3] = [2, 63, 0];

fn bed(instance: &Instance, kind: &str) {
    instance.command(&format!("setblock 1 63 0 {kind}[facing=east,part=foot]"));
    instance.command(&format!("setblock 2 63 0 {kind}[facing=east,part=head]"));
}

async fn stand(instance: &Instance, name: &str, z: f64) -> TestClient {
    let mut client = joined(instance, name).await;
    client.move_to(0.5, 63.0, z).await.unwrap();
    seen(&mut client, 300).await;
    client
}

fn said(got: &[Seen], line: &str) -> bool {
    got.iter()
        .any(|s| matches!(s, Seen::Message(t) | Seen::ActionBar(t) if t == line))
}

fn teleported(got: &[Seen]) -> Option<(f64, f64, f64)> {
    got.iter().rev().find_map(|s| match s {
        Seen::Teleport { position, .. } => Some(*position),
        _ => None,
    })
}

/// Walks around the bed or the anchor to where Ann can reach.
async fn walk_to_ann(bob: &mut TestClient) {
    for (x, z) in [(0.5, 3.5), (5.5, 3.5), (5.5, 0.5)] {
        bob.move_to(x, 63.0, z).await.unwrap();
    }
}

/// The poses that the client was shown for entity `id`, or for any when `None`.
fn poses(got: &[Other]) -> Vec<u8> {
    got.iter()
        .filter_map(|o| match o {
            Other::Posed { pose, .. } => Some(*pose),
            _ => None,
        })
        .collect()
}

const SLEEPING: u8 = 2;

#[tokio::test]
async fn a_player_sleeps_through_the_night_and_wakes_in_the_morning() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    bed(&instance, "red_bed");
    instance.command("time set night");
    seen(&mut ann, 300).await;

    ann.use_item_on([1, 63, 0], BlockFace::Up, 1).await.unwrap();
    let got = seen(&mut ann, 800).await;
    assert!(said(&got, "block.minecraft.set_spawn"), "{got:?}");
    assert!(said(&got, "sleep.skipping_night"), "{got:?}");

    // Deep sleep takes 100 ticks, then it is morning and Ann stands beside the bed.
    let got = seen(&mut ann, 6_000).await;
    let at = teleported(&got).unwrap_or_else(|| panic!("Ann did not get up: {got:?}"));
    assert!((at.1 - 63.0).abs() < 0.01, "{at:?}");
    let day = ann.time().unwrap().1;
    assert!((24_000..24_200).contains(&day), "{day}");
    instance.shutdown().await;
}

#[tokio::test]
async fn half_the_players_are_counted_and_one_may_get_up_again() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    bed(&instance, "red_bed");
    let mut bob = stand(&instance, "Bob", 1.5).await;
    instance.command("time set night");
    seen(&mut ann, 300).await;
    ann.others_for(Duration::from_millis(100)).await.unwrap();
    bob.others_for(Duration::from_millis(100)).await.unwrap();

    ann.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let got = seen(&mut ann, 800).await;
    assert!(said(&got, "sleep.players_sleeping(1,2)"), "{got:?}");
    let others = bob.others_for(Duration::from_millis(300)).await.unwrap();
    assert!(poses(&others).contains(&SLEEPING), "{others:?}");

    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let got = seen(&mut bob, 500).await;
    assert!(said(&got, "block.minecraft.bed.occupied"), "{got:?}");

    ann.leave_bed().await.unwrap();
    let got = seen(&mut ann, 800).await;
    assert!(teleported(&got).is_some(), "{got:?}");
    assert!(said(&got, "sleep.players_sleeping(0,2)"), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bed_refuses_by_day_and_from_too_far_but_keeps_the_spawn_point() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    bed(&instance, "red_bed");
    ann.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let got = seen(&mut ann, 500).await;
    assert!(said(&got, "block.minecraft.set_spawn"), "{got:?}");
    assert!(said(&got, "block.minecraft.bed.no_sleep"), "{got:?}");

    ann.move_to(-3.5, 63.0, 0.5).await.unwrap();
    ann.use_item_on(HEAD, BlockFace::Up, 2).await.unwrap();
    let got = seen(&mut ann, 500).await;
    assert!(said(&got, "block.minecraft.bed.too_far_away"), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_straw_bed_sets_no_spawn_point_and_falls_apart_after_use() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    bed(&instance, "straw_bed");
    instance.command("time set night");
    seen(&mut ann, 300).await;
    ann.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let got = seen(&mut ann, 500).await;
    assert!(!said(&got, "block.minecraft.set_spawn"), "{got:?}");
    ann.leave_bed().await.unwrap();
    seen(&mut ann, 500).await;
    let air = common::building::state("air");
    assert_eq!(ann.block_at(2, 63, 0), air);
    assert_eq!(ann.block_at(1, 63, 0), air);
    instance.shutdown().await;
}

/// Ann joins with a sword. She joins before Bob, so that her client is told of him.
async fn killer(instance: &Instance) -> TestClient {
    let mut ann = joined(instance, "Ann").await;
    ann.move_to(7.0, 63.0, 0.5).await.unwrap();
    instance.command("give Ann netherite_sword");
    ann
}

/// Bob as Ann's client numbers it, from what it was told lately.
async fn target(ann: &mut TestClient) -> Option<i32> {
    spawned(&ann.others_for(Duration::from_millis(700)).await.unwrap())
}

fn spawned(others: &[Other]) -> Option<i32> {
    others.iter().rev().find_map(|o| match o {
        Other::Spawned { id, .. } => Some(*id),
        _ => None,
    })
}

/// Kills Bob with Ann's sword and lets Bob respawn; returns what Bob saw.
async fn die_and_respawn(ann: &mut TestClient, bob: &mut TestClient, bob_seen: i32) -> Vec<Seen> {
    // Three blows kill; a fourth makes up for one that came too soon to count.
    for _ in 0..4 {
        ann.attack(bob_seen).await.unwrap();
        bob.fought_for(Duration::from_millis(800)).await.unwrap();
    }
    bob.respawn().await.unwrap();
    seen(bob, 1_500).await
}

#[tokio::test]
async fn a_player_respawns_at_its_bed_and_at_the_world_spawn_once_the_bed_is_gone() {
    let instance = start(&world("survival", 8.5, None), "stone").await;
    let mut ann = killer(&instance).await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    bed(&instance, "red_bed");
    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    seen(&mut bob, 500).await;
    walk_to_ann(&mut bob).await;

    let got = die_and_respawn(&mut ann, &mut bob, id).await;
    let at = teleported(&got).unwrap_or_else(|| panic!("no bed respawn: {got:?}"));
    assert!((at.0 - 2.0).abs() <= 2.0 && at.2.abs() <= 2.0, "{at:?}");

    instance.command("setblock 2 63 0 air");
    walk_to_ann(&mut bob).await;
    ann.move_to(7.0, 63.0, 0.5).await.unwrap();
    let id = target(&mut ann).await.unwrap_or(id);
    let got = die_and_respawn(&mut ann, &mut bob, id).await;
    assert!(said(&got, "block.minecraft.spawn.not_valid"), "{got:?}");
    assert_eq!(teleported(&got), None, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_charged_anchor_sets_the_spawn_point_in_the_nether_and_spends_a_charge() {
    let config = "[worlds]\nview-distance = 2\ndefault = \"orewyn:world\"\n\
         [worlds.\"orewyn:world\"]\ntype = \"minecraft:the_nether\"\ngame-mode = \"survival\"\n\
         generator = \"test:flat\"\nspawn = [8.5, 63.0, 0.5]\n";
    let instance = start(config, "stone").await;
    let mut ann = killer(&instance).await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    instance.command("setblock 2 63 0 respawn_anchor");
    instance.command("give Bob glowstone 2");
    seen(&mut bob, 300).await;
    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    bob.use_item_on(HEAD, BlockFace::Up, 2).await.unwrap();
    seen(&mut bob, 500).await;
    bob.select_slot(1).await.unwrap();
    bob.use_item_on(HEAD, BlockFace::Up, 3).await.unwrap();
    let got = seen(&mut bob, 500).await;
    assert!(said(&got, "block.minecraft.set_spawn"), "{got:?}");
    let charges = |n: u8| common::building::state_of(&format!("respawn_anchor[charges={n}]"));
    assert_eq!(bob.block_at(2, 63, 0), charges(2));

    walk_to_ann(&mut bob).await;
    let got = die_and_respawn(&mut ann, &mut bob, id).await;
    let at = teleported(&got).unwrap_or_else(|| panic!("no anchor respawn: {got:?}"));
    assert!(
        (at.0 - 2.5).abs() <= 1.0 && (at.2 - 0.5).abs() <= 1.0,
        "{at:?}"
    );
    assert_eq!(bob.block_at(2, 63, 0), charges(1));
    instance.shutdown().await;
}

#[tokio::test]
async fn the_respawn_point_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = world("survival", 8.5, Some(&path));
    let instance = start(&config, "stone").await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    bed(&instance, "red_bed");
    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    seen(&mut bob, 500).await;
    walk_to_ann(&mut bob).await;
    seen(&mut bob, 200).await;
    drop(bob);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = killer(&instance).await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    walk_to_ann(&mut bob).await;
    let got = die_and_respawn(&mut ann, &mut bob, id).await;
    let at = teleported(&got).unwrap_or_else(|| panic!("no bed respawn: {got:?}"));
    assert!((at.0 - 2.0).abs() <= 2.0 && at.2.abs() <= 2.0, "{at:?}");
    instance.shutdown().await;
}
