//! Mobs spawn by themselves as vanilla's cycle has them, within its caps, and despawn far
//! from players (ADR-0275).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

mod eggs;
mod spawners;
mod spread;
pub(crate) mod structures;

use std::collections::BTreeMap;
use std::time::Duration;

use crate::common;

use common::building::{joined, start, world};
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

/// The mobs that the client was told of and not yet told to forget, by ID.
async fn watch(client: &mut TestClient, mobs: &mut BTreeMap<i32, (f64, f64, f64)>, ms: u64) {
    for seen in client.others_for(Duration::from_millis(ms)).await.unwrap() {
        match seen {
            Other::Spawned { id, position, .. } => {
                mobs.insert(id, position);
            }
            Other::Removed(ids) => ids.iter().for_each(|id| {
                mobs.remove(id);
            }),
            _ => {}
        }
    }
}

/// A flat stone world at midnight, where monsters spawn on the surface.
async fn at_midnight(rules: &[&str]) -> (Instance, TestClient) {
    let config = world("creative", 0.5, None).replace(
        "generator",
        "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\ngenerator",
    );
    let instance = start(&config, "stone").await;
    for rule in rules {
        instance.command(rule);
    }
    instance.command("gamerule advance_time false");
    instance.command("time set midnight");
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

#[tokio::test]
async fn monsters_spawn_in_the_dark_within_the_cap_and_away_from_the_player() {
    let (instance, mut ann) = at_midnight(&[]).await;
    let mut mobs = BTreeMap::new();
    for _ in 0..10 {
        watch(&mut ann, &mut mobs, 500).await;
        assert!(mobs.len() <= 70, "{} mobs", mobs.len());
    }
    assert!(!mobs.is_empty(), "nothing spawned");
    for &(x, y, z) in mobs.values() {
        assert!((y - 63.0).abs() < 1.0, "not on the floor: {x} {y} {z}");
        let away = ((x - 0.5).powi(2) + (z - 0.5).powi(2)).sqrt();
        assert!(away > 23.0, "spawned {away} blocks from the player");
    }

    // Straight above, more than 128 blocks away, they all despawn.
    instance.command("gamerule spawn_mobs false");
    instance.command("tp Ann 0.5 250 0.5");
    for _ in 0..20 {
        watch(&mut ann, &mut mobs, 250).await;
    }
    assert!(mobs.is_empty(), "{} mobs did not despawn", mobs.len());
    instance.shutdown().await;
}

#[tokio::test]
async fn nothing_spawns_when_the_game_rule_forbids_monsters() {
    let (instance, mut ann) = at_midnight(&["gamerule spawn_monsters false"]).await;
    let mut mobs = BTreeMap::new();
    watch(&mut ann, &mut mobs, 3_000).await;
    assert!(mobs.is_empty(), "{mobs:?}");
    instance.shutdown().await;
}
