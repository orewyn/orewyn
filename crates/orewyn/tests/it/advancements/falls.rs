//! Falling and sliding down honey earn advancements (issue #1047).

use crate::common::folders::vanilla_advancements;
use crate::common::scene;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::Fought;

use super::{earned, saved};
use crate::common::building::{joined, world};
use crate::common::worlds::seen;
use crate::environment::{teleported, watch};

/// Long enough for a tick to take a move.
const TICKS: u64 = 120;

#[tokio::test]
async fn a_fall_from_the_top_of_the_world_to_its_bottom_earns_caves_and_cliffs() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let instance = scene::start(&world("survival", 0.5, Some(&folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // Nothing of the fall is taken, so Ann lives to be told of it.
    instance.command("effect give Ann resistance 60 4");
    teleported(&instance, &mut ann, 320.0).await;
    for step in 1..38 {
        let y = 320.0 - 10.0 * f64::from(step);
        ann.move_in_air(0.5, y, 0.5).await.unwrap();
        // A tick keeps only the last move that reached it.
        seen(&mut ann, TICKS).await;
    }
    ann.move_to(0.5, -60.0, 0.5).await.unwrap();
    seen(&mut ann, 500).await;
    drop(ann);
    instance.shutdown().await;

    earned(
        &saved(&folder),
        "adventure/fall_from_world_height",
        "fall_from_world_height",
    );
}

#[tokio::test]
async fn falling_after_a_wind_charge_throws_the_player_up_earns_who_needs_rockets() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let instance = scene::start(&world("survival", 0.5, Some(&folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    instance.command("give Ann wind_charge");
    seen(&mut ann, 600).await;
    let down = (0.0, 90.0);
    ann.use_item(InteractionHand::MainHand, down, 1)
        .await
        .unwrap();
    seen(&mut ann, 600).await;
    // The client moves as the push makes it: up, then down again.
    for y in [66.0, 69.0, 71.0, 70.8, 68.0, 65.0] {
        ann.move_in_air(0.5, y, 0.5).await.unwrap();
        seen(&mut ann, TICKS).await;
    }
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    seen(&mut ann, 500).await;
    drop(ann);
    instance.shutdown().await;

    earned(
        &saved(&folder),
        "adventure/who_needs_rockets",
        "who_needs_rockets",
    );
}

#[tokio::test]
async fn sliding_down_a_honey_block_earns_sticky_situation_and_breaks_the_fall() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let instance = scene::start(&world("survival", 0.5, Some(&folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for y in 63..80 {
        instance.command(&format!("setblock 1 {y} 0 honey_block"));
    }
    seen(&mut ann, 600).await;
    teleported(&instance, &mut ann, 78.0).await;
    // Beside the honey: its side is a sixteenth inside its block.
    let x = 1.0625 - 0.3;
    for step in 0..30 {
        let y = 78.0 - 0.5 * f64::from(step);
        ann.move_in_air(x, y, 0.5).await.unwrap();
        seen(&mut ann, TICKS).await;
    }
    ann.move_to(x, 63.0, 0.5).await.unwrap();
    let got = watch(&mut ann, 500).await;
    let hurt = |f: &Fought| matches!(f, Fought::Health(h) if *h < 20.0);
    assert!(!got.iter().any(hurt), "{got:?}");
    drop(ann);
    instance.shutdown().await;

    earned(
        &saved(&folder),
        "adventure/honey_block_slide",
        "honey_block_slide",
    );
}
