//! Arrows, tridents and thrown things are saved with their chunks (ADR i1124): they are there
//! after a restart.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::entity::{Entity, EntityChunk};
use orewyn::tools::testclient::{Other, TestClient};
use orewyn::vanilla::progress::DATA_VERSION;
use orewyn::wire::{Nbt, NbtCompound, NbtList};
use uuid::Uuid;

use crate::bows::shoot;
use crate::common::building::{joined, start, world};
use crate::common::inventory::Player;

const DIMENSION: &str = "minecraft:overworld";
/// Straight down at the feet of the shooter.
const DOWN: (f32, f32) = (180.0, 80.0);

fn config(dir: &Path) -> String {
    world("survival", 0.5, Some(dir))
}

fn version() -> i32 {
    i32::try_from(DATA_VERSION).unwrap()
}

/// A client that has seen what there is around the spawn, told of anew by a return.
async fn comes_back(instance: &Instance, client: &mut TestClient, name: &str) -> Vec<Other> {
    let pause = Duration::from_secs(2);
    instance.command(&format!("tp {name} 1000 63 0"));
    client.others_for(pause).await.unwrap();
    instance.command(&format!("tp {name} 0.5 63 30.5"));
    client.others_for(pause).await.unwrap()
}

/// The UUID and the position of the first thing that is no player.
fn thing(of: &[Other]) -> Option<(Uuid, (f64, f64, f64))> {
    of.iter().find_map(|o| match o {
        Other::Spawned { uuid, position, .. } => Some((*uuid, *position)),
        _ => None,
    })
}

fn position_of(of: &[Other], uuid: Uuid) -> Option<(f64, f64, f64)> {
    of.iter().find_map(|o| match o {
        Other::Spawned {
            uuid: u, position, ..
        } if *u == uuid => Some(*position),
        _ => None,
    })
}

/// How many of the item `name` the player holds.
fn held(player: &Player, name: &str) -> i32 {
    let id = crate::common::building::item(name);
    let slots = player.own.slots.iter().filter(|s| s.1.item == id);
    slots.map(|s| s.1.count).sum()
}

/// Ann in survival with `items`, away from the spawn so that who joins later does not stand
/// on what she shot.
async fn ann(instance: &Instance, items: &[&str]) -> TestClient {
    let mut ann = joined(instance, "Ann").await;
    instance.command("tp Ann 0.5 63 8.5");
    for item in items {
        instance.command(&format!("give Ann {item} 1"));
    }
    ann.others_for(Duration::from_millis(600)).await.unwrap();
    ann
}

#[tokio::test]
async fn an_arrow_in_the_ground_is_there_after_a_restart_and_is_picked_up() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir.path().join("world"));
    let instance = start(&config, "stone").await;
    let mut shooter = ann(&instance, &["bow", "arrow"]).await;
    shoot(&mut shooter, DOWN, 600).await;
    // She leaves before the arrow stops shaking, when it could be picked up.
    let got = shooter
        .others_for(Duration::from_millis(100))
        .await
        .unwrap();
    let (uuid, _) = thing(&got).expect("the arrow is shown");
    instance.command("tp Ann 1000 63 0");
    shooter.others_for(Duration::from_secs(1)).await.unwrap();
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut bob = Player::new(joined(&instance, "Bob").await);
    let got = comes_back(&instance, &mut bob.client, "Bob").await;
    let at = position_of(&got, uuid).expect("the arrow is saved");
    instance.command(&format!("tp Bob {} {} {}", at.0, at.1, at.2));
    bob.until(|b| held(b, "arrow") == 1).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_snowball_in_flight_is_there_after_a_restart_and_falls_on() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir.path().join("world"));
    let instance = start(&config, "stone").await;
    let mut thrower = ann(&instance, &["snowball"]).await;
    thrower
        .use_item(InteractionHand::MainHand, (0.0, -90.0), 1)
        .await
        .unwrap();
    let got = thrower
        .others_for(Duration::from_millis(300))
        .await
        .unwrap();
    let (uuid, _) = thing(&got).expect("the snowball is shown");
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut bob = joined(&instance, "Bob").await;
    // It flies only while a player is near, so it has not moved while Bob was away.
    let got = comes_back(&instance, &mut bob, "Bob").await;
    let at = position_of(&got, uuid).expect("the snowball is saved");
    assert!(at.1 > 64.0, "it is still up: {at:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_saved_trident_is_still_its_owner_s() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir.path().join("world"));
    let instance = start(&config, "stone").await;
    let mut thrower = ann(&instance, &["trident"]).await;
    shoot(&mut thrower, DOWN, 700).await;
    let got = thrower
        .others_for(Duration::from_millis(100))
        .await
        .unwrap();
    let (uuid, _) = thing(&got).expect("the trident is shown");
    instance.command("tp Ann 1000 63 0");
    thrower.others_for(Duration::from_secs(1)).await.unwrap();
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let mut bob = Player::new(joined(&instance, "Bob").await);
    let got = comes_back(&instance, &mut bob.client, "Bob").await;
    let at = position_of(&got, uuid).expect("the trident is saved");
    instance.command(&format!("tp Bob {} {} {}", at.0, at.1, at.2));
    bob.wait(1000).await;
    assert_eq!(held(&bob, "trident"), 0, "it is Ann's");
    instance.command("tp Bob 1000 63 0");
    instance.command(&format!("tp Ann {} {} {}", at.0, at.1, at.2));
    ann.until(|a| held(a, "trident") == 1).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_tipped_arrow_in_the_ground_is_picked_up_as_one_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir.path().join("world"));
    let instance = start(&config, "stone").await;
    let mut shooter = ann(&instance, &["bow", "tipped_arrow"]).await;
    shoot(&mut shooter, DOWN, 600).await;
    shooter
        .others_for(Duration::from_millis(100))
        .await
        .unwrap();
    instance.command("tp Ann 1000 63 0");
    shooter.others_for(Duration::from_secs(1)).await.unwrap();
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut bob = Player::new(joined(&instance, "Bob").await);
    instance.command("tp Bob 0.5 63 8.5");
    bob.until(|b| held(b, "tipped_arrow") == 1).await;
    instance.shutdown().await;
}

/// An arrow in the floor as vanilla writes it.
fn vanilla_arrow(uuid: Uuid) -> Entity {
    let ints = uuid.as_bytes().as_chunks::<4>().0;
    let ints: Vec<i32> = ints.iter().map(|p| i32::from_be_bytes(*p)).collect();
    let doubles = |v: [f64; 3]| Nbt::List(NbtList::new(v.map(Nbt::Double).to_vec()).unwrap());
    let item = NbtCompound::new()
        .with("id", Nbt::String("minecraft:arrow".into()))
        .with("count", Nbt::Int(1));
    let nbt = NbtCompound::new()
        .with("id", Nbt::String("minecraft:arrow".into()))
        .with("UUID", Nbt::IntArray(ints))
        .with("Pos", doubles([0.5, 63.0, 8.5]))
        .with("inGround", Nbt::Byte(1))
        .with("pickup", Nbt::Byte(1))
        .with("life", Nbt::Short(38))
        .with("item", Nbt::Compound(item));
    Entity::decode(&nbt)
}

#[tokio::test]
async fn an_arrow_of_an_anvil_world_is_picked_up_and_one_that_stays_is_written_as_vanilla_does() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    let instance = start(&config, "stone").await;
    let mut first = joined(&instance, "Ann").await;
    first.others_for(Duration::from_secs(1)).await.unwrap();
    instance.shutdown().await;

    let folder = WorldFolder::new(&path);
    let (taken, kept) = (Uuid::from_u128(0x1124), Uuid::from_u128(0x2248));
    let mut other = vanilla_arrow(kept);
    other.base.pos = Some([0.5, 63.0, 12.5]);
    let chunk = EntityChunk {
        data_version: Some(version()),
        entities: vec![vanilla_arrow(taken), other],
        extra: NbtCompound::new(),
    };
    let mut regions = folder.entities(DIMENSION, true).unwrap();
    chunk.save(&mut regions, 0, 0, 0).unwrap();
    drop(regions);

    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("tp Ann 0.5 63 8.5");
    ann.until(|a| held(a, "arrow") == 1).await;
    instance.shutdown().await;

    let mut regions = folder.entities(DIMENSION, false).unwrap();
    let chunk = EntityChunk::load(&mut regions, 0, 0, version())
        .unwrap()
        .expect("the other arrow stays");
    assert_eq!(chunk.entities.len(), 1, "{chunk:?}");
    let extra = &chunk.entities[0].extra;
    assert_eq!(extra.get("inGround"), Some(&Nbt::Byte(1)), "{extra:?}");
    assert_eq!(extra.get("pickup"), Some(&Nbt::Byte(1)), "{extra:?}");
    assert!(extra.get("item").is_some(), "{extra:?}");
}
