//! Ice balls, and the damage that they and snowballs do (issue #2865).

use std::time::Duration;

use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::Fought;

use super::{EAST, pair, throw};
use crate::common;
use crate::common::clock::InGame;
use crate::common::plugins;
use crate::mobs_hurt::{config, next, spawned};
use crate::mobs_shot::lane;
use crate::plugins::any_entity::health;
use common::building::{joined, start_plugins};

#[tokio::test]
async fn another_player_sees_a_thrown_ice_ball() {
    let (instance, mut ann, mut bob) = pair("ice_ball 16").await;
    // North, away from Bob, and up.
    throw(&mut ann, (180.0, -30.0), 1).await;
    let got = bob.others_in(Duration::from_millis(600)).await.unwrap();
    assert_eq!(spawned(&got, "ice_ball").len(), 1, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_ice_ball_hurts_a_player_by_its_speed() {
    let (instance, mut ann, mut bob) = pair("ice_ball 16").await;
    throw(&mut ann, (EAST, 0.0), 1).await;
    let got = bob.fought_in(Duration::from_millis(600)).await.unwrap();
    // A little under 1.5 blocks a tick, times 1.3, rounded up.
    assert!(got.contains(&Fought::Health(18.0)), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_snowball_lowers_the_health_of_a_blaze() {
    let dir = plugins::package_of("orewyn_test_entities");
    let instance = start_plugins(&dir, &config(None)).await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann snowball");
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    lane(&instance);
    instance.command("summon blaze 3.5 63 0.5 {NoAI:1b}");
    let seen = next(&mut ann, |s| !spawned(s, "blaze").is_empty()).await;
    let blaze = spawned(&seen, "blaze")[0];
    // The mobs of the core give a blaze no health, so a plugin does: here 5.
    instance.command("any shrink @e[type=blaze]");
    ann.others_in(Duration::from_millis(500)).await.unwrap();
    ann.use_item(InteractionHand::MainHand, (EAST, 8.0), 1)
        .await
        .unwrap();
    // A snowball does 3 damage to a blaze.
    next(&mut ann, |s| health(s, blaze, 2.0)).await;
    instance.shutdown().await;
}
