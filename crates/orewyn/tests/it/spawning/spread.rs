//! Players appear around the world spawn by `respawn_radius`, and spectators want no chunks
//! when `spectators_generate_chunks` is off, as a client sees it (issue #1043).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;
use common::beds::teleported;
use common::building::{joined, start, world};
use common::worlds::{join, seen};
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

/// A survival world whose spawn point the generator names, at `(0, 63, 0)`.
const GENERATED_SPAWN: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
     game-mode = \"survival\"\ngenerator = \"test:flat\"\n";

async fn with_radius(config: &str, radius: u32) -> Instance {
    let instance = start(config, "stone").await;
    instance.command(&format!("gamerule respawn_radius {radius}"));
    instance
}

/// Where the instance moves a player who just joined, if it does.
async fn placed(instance: &Instance, name: &str) -> Option<(f64, f64, f64)> {
    let (mut client, _) = join(instance, name).await;
    teleported(&seen(&mut client, 1_500).await)
}

/// Whether `at` is the middle of a block of the ground within `radius` of the spawn block.
fn around_spawn((x, y, z): (f64, f64, f64), radius: f64) -> bool {
    let near = |v: f64| (v - 0.5).abs() <= radius && (v - 0.5).fract().abs() < f64::EPSILON;
    near(x) && near(z) && (y - 63.0).abs() < f64::EPSILON
}

#[tokio::test]
async fn new_players_appear_within_the_radius_of_the_spawn_point() {
    let instance = with_radius(GENERATED_SPAWN, 3).await;
    let mut places = Vec::new();
    for name in ["Ann", "Bob", "Cat", "Dee"] {
        let at = placed(&instance, name).await;
        let at = at.unwrap_or_else(|| panic!("{name} was not moved"));
        assert!(around_spawn(at, 3.0), "{name} at {at:?}");
        places.push(at);
    }
    // 49 columns: four players on one of them would be no spread.
    assert!(places.iter().any(|p| *p != places[0]), "{places:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_radius_of_zero_leaves_players_on_the_spawn_point() {
    let instance = with_radius(GENERATED_SPAWN, 0).await;
    assert_eq!(placed(&instance, "Ann").await, None);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_spawn_point_of_the_config_is_exact() {
    let instance = with_radius(&world("survival", 0.5, None), 10).await;
    assert_eq!(placed(&instance, "Ann").await, None);
    instance.shutdown().await;
}

async fn die_and_come_back(instance: &Instance, client: &mut TestClient) -> (f64, f64, f64) {
    instance.command("effect give Ann instant_damage 1 10");
    client.fought_for(Duration::from_millis(800)).await.unwrap();
    client.respawn().await.unwrap();
    let got = seen(client, 1_500).await;
    teleported(&got).unwrap_or_else(|| panic!("not moved: {got:?}"))
}

#[tokio::test]
async fn a_dead_player_without_a_bed_respawns_within_the_radius() {
    let instance = with_radius(GENERATED_SPAWN, 3).await;
    instance.command("gamerule keep_inventory true");
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann, 500).await;
    let at = die_and_come_back(&instance, &mut ann).await;
    assert!(around_spawn(at, 3.0), "{at:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_spectator_wants_no_chunks_while_the_rule_is_off() {
    let config = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
         game-mode = \"spectator\"\ngenerator = \"test:flat\"\n";
    let instance = start(config, "stone").await;
    instance.command("gamerule spectators_generate_chunks false");
    let (mut ann, _) = join(&instance, "Ann").await;
    let none = ann
        .wait_for_chunks(1, Duration::from_secs(2))
        .await
        .unwrap();
    assert!(!none, "a spectator alone loaded chunks");
    instance.command("gamerule spectators_generate_chunks true");
    let got = ann.wait_for_chunks(25, Duration::from_secs(30)).await;
    assert!(got.unwrap());
    instance.shutdown().await;
}
