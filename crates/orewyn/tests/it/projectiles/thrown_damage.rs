//! Ice balls, and the damage that they and snowballs do (issue #2865).

use crate::common::answers::command_seen;
use crate::common::scene;
use crate::common::worlds::{fought_until, no_others_for};
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Fought, Other};

use super::{EAST, pair, throw};
use crate::common;
use crate::common::plugins;
use crate::mobs_hurt::{config, next, spawned};
use crate::plugins::any_entity::health;
use common::building::{joined, start_plugins};
use common::worlds::others_until;

#[tokio::test]
async fn another_player_sees_a_thrown_ice_ball() {
    let (instance, mut ann, mut bob) = pair("ice_ball 16").await;
    // North, away from Bob, and up.
    throw(&mut ann, (180.0, -30.0), 1).await;
    let ball = |got: &[Other]| !spawned(got, "ice_ball").is_empty();
    let got = others_until(&mut bob, ball).await;
    assert_eq!(spawned(&got, "ice_ball").len(), 1, "{got:?}");
    no_others_for(&mut bob, 600, |o| matches!(o, Other::Spawned { .. })).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_ice_ball_hurts_a_player_by_its_speed() {
    let (instance, mut ann, mut bob) = pair("ice_ball 16").await;
    throw(&mut ann, (EAST, 0.0), 1).await;
    // A little under 1.5 blocks a tick, times 1.3, rounded up.
    let hit = Fought::Health(18.0);
    let got = fought_until(&mut bob, |got| got.contains(&hit)).await;
    assert!(got.contains(&hit), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_snowball_lowers_the_health_of_a_blaze() {
    let dir = plugins::package_of("orewyn_test_entities");
    let instance = start_plugins(&scene::add(dir.clone()), &config(None)).await;
    let mut ann = joined(&instance, "Ann").await;
    scene::stack(&instance, "Ann", "snowball");
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    scene::summon(&instance, "blaze", [3.5, 63.0, 0.5], "{NoAI:1b}");
    let seen = next(&mut ann, |s| !spawned(s, "blaze").is_empty()).await;
    let blaze = spawned(&seen, "blaze")[0];
    // The mobs of the core give a blaze no health, so a plugin does: here 5.
    let shrink = "any shrink @e[type=blaze]";
    command_seen(&instance, &mut ann, shrink).await;
    ann.use_item(InteractionHand::MainHand, (EAST, 8.0), 1)
        .await
        .unwrap();
    // A snowball does 3 damage to a blaze.
    next(&mut ann, |s| health(s, blaze, 2.0)).await;
    instance.shutdown().await;
}
