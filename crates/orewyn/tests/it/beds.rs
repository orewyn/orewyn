//! Sleeping in beds, as a client sees it (issue #257).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;
use crate::statistics::Screen;
use common::beds::{HEAD, SLEEPING, bed, poses, said, stand, teleported};
use common::building::{joined, start, world};
use common::worlds::seen;
use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use std::time::Duration;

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
    let screen = Screen::ask(&mut ann).await;
    assert_eq!(screen.custom("sleep_in_bed"), Some(1));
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

#[tokio::test]
async fn a_sleeper_who_leaves_comes_back_beside_the_bed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let instance = start(&world("survival", 0.5, Some(&path)), "stone").await;
    let mut bob = stand(&instance, "Bob", 1.5).await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    bed(&instance, "red_bed");
    instance.command("time set night");
    seen(&mut ann, 300).await;
    ann.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    seen(&mut ann, 500).await;
    drop(ann);
    bob.others_for(Duration::from_millis(500)).await.unwrap();

    let _ann = joined(&instance, "Ann").await;
    let got = bob.others_for(Duration::from_millis(700)).await.unwrap();
    let at = got.iter().find_map(|o| match o {
        Other::Spawned { position, .. } => Some(*position),
        _ => None,
    });
    let at = at.unwrap_or_else(|| panic!("Ann did not come back: {got:?}"));
    // Beside the bed, on the floor, not in it.
    assert!((at.1 - 63.0).abs() < 0.01, "{at:?}");
    assert!(at.2.abs() > 0.9 || at.0 < 1.0 || at.0 > 3.0, "{at:?}");
    instance.shutdown().await;
}
