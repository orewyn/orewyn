//! `allow-flight` for a player on foot: the instance judges what they stand on.

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{KeptAlive, TestClient};
use orewyn::wire::{Nbt, NbtCompound};

use crate::common::building::{self, joined};
use crate::common::worlds::seen;
use crate::common::{plugins, scene};
use crate::saved_entities::{create, doubles, write};

/// A survival world with a floor at 63, and `storage` below its other keys.
async fn world_of(name: &str, storage: &str) -> (Instance, TestClient) {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
    ]));
    let config = format!(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"survival\"\n\
         generator = \"test:flat\"\nphysics = \"vanilla:physics\"\nmobs = \"test:herd\"\n\
         spawn = [0.5, 63.0, 0.5]\n{storage}"
    );
    let instance = plugins::start(&dir, &config).await;
    let ann = joined(&instance, name).await;
    (instance, ann)
}

async fn world() -> (Instance, TestClient) {
    world_of("Ann", "").await
}

/// Why the client was sent away, if it was, within longer than a player may float.
async fn sent_away(client: &mut TestClient) -> Option<String> {
    match client
        .keep_alive_for(Duration::from_secs(7), true)
        .await
        .unwrap()
    {
        KeptAlive::Disconnected(why) => Some(why),
        KeptAlive::Open(_) => None,
    }
}

#[tokio::test]
async fn a_player_who_stays_in_the_air_is_kicked() {
    let (instance, mut ann) = world().await;
    ann.move_to(0.5, 73.0, 0.5).await.unwrap();
    assert_eq!(
        sent_away(&mut ann).await.as_deref(),
        Some("multiplayer.disconnect.flying")
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_above_the_build_height_is_kicked() {
    let (instance, mut ann) = world().await;
    // Up past the top of the world, in moves that are not too fast.
    for step in 1..=30 {
        let y = 9.0f64.mul_add(f64::from(step), 63.0);
        ann.move_in_air(0.5, y, 0.5).await.unwrap();
        seen(&mut ann, 100).await;
    }
    assert_eq!(
        sent_away(&mut ann).await.as_deref(),
        Some("multiplayer.disconnect.flying")
    );
    instance.shutdown().await;
}

/// Summons `kind` in the air with its feet at `feet`, and stands the player on its top.
async fn stands_on(kind: &str, feet: f64, top: f64) {
    let (instance, mut ann) = world().await;
    scene::summon(&instance, kind, [0.5, feet, 0.5], "{NoGravity:1b}");
    seen(&mut ann, 1000).await;
    ann.move_to(0.5, top, 0.5).await.unwrap();
    ann.move_to(0.6, top, 0.5).await.unwrap();
    assert_eq!(sent_away(&mut ann).await, None, "{kind}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_may_stand_on_a_boat_in_the_air() {
    // Only a saved boat can hang in the air.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    create(&building::world("survival", 0.5, Some(&path))).await;
    let boat = NbtCompound::new()
        .with("id", Nbt::String("minecraft:oak_boat".into()))
        .with("Pos", doubles([2.5, 72.0, 2.5]))
        .with("NoGravity", Nbt::Byte(1));
    write(&path, &[boat]);
    let storage = format!("storage = \"vanilla:anvil\"\npath = {:?}\n", path.display());
    // Bob, because the save already holds Ann.
    let (instance, mut ann) = world_of("Bob", &storage).await;
    seen(&mut ann, 1000).await;
    ann.move_to(2.5, 72.5625, 2.5).await.unwrap();
    ann.move_to(2.6, 72.5625, 2.5).await.unwrap();
    assert_eq!(sent_away(&mut ann).await, None);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_may_stand_on_a_shulker_in_the_air() {
    stands_on("shulker", 72.0, 73.0).await;
}

#[tokio::test]
async fn a_player_may_stand_on_a_happy_ghast_in_the_air() {
    stands_on("happy_ghast", 69.0, 73.0).await;
}
