//! Arrows, tridents and thrown things are saved with their chunks (ADR-0464): they are there
//! after a restart.

mod airborne;

use crate::common::answers::seen_until;
use crate::common::clock::InGame;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::entity::EntityChunk;
use orewyn::tools::testclient::{Other, Seen, TestClient};
use orewyn::wire::{Nbt, NbtCompound};
use uuid::Uuid;

use crate::bows::shoot;
use crate::common::building::{item, joined, start, world};
use crate::common::inventory::Player;
use crate::common::movement::PATIENCE;
use crate::common::worlds::{entity_kind, others_until};
use crate::saved_entities::{DIMENSION, doubles, uuid_tag, version, write};

/// Straight down at the feet of the shooter.
const DOWN: (f32, f32) = (180.0, 80.0);

fn config(dir: &Path) -> String {
    world("survival", 0.5, Some(dir))
}

/// Sends `name` far away and waits until the client has forgotten where the things are.
async fn leaves(instance: &Instance, client: &mut TestClient, name: &str) {
    instance.command(&format!("tp {name} 1000 63 0"));
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while client.block_at(0, 62, 8).is_some() {
        assert!(tokio::time::Instant::now() < deadline, "{name} stays");
        client.others_in(Duration::from_millis(100)).await.unwrap();
    }
}

/// What a client sees of the things around the spawn, told of anew by a return.
async fn comes_back(instance: &Instance, client: &mut TestClient, name: &str) -> Vec<Other> {
    leaves(instance, client, name).await;
    instance.command(&format!("tp {name} 0.5 63 30.5"));
    let player = entity_kind("player");
    let thing = |o: &Other| matches!(o, Other::Spawned { kind, .. } if *kind != player);
    others_until(client, |got| got.iter().any(thing)).await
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
    let id = item(name);
    let slots = player.own.slots.iter().filter(|s| s.1.item == id);
    slots.map(|s| s.1.count).sum()
}

/// Whether the client's own inventory shows each of `ids`.
fn has_all(seen: &Seen, ids: &[i32]) -> bool {
    let Seen::Screen(screen) = seen else {
        return false;
    };
    screen.window == 0 && ids.iter().all(|&i| screen.total(i) > 0)
}

/// Ann in survival with `items`, away from the spawn so that who joins later does not stand
/// on what she shot.
async fn ann(instance: &Instance, items: &[&str]) -> TestClient {
    let mut ann = joined(instance, "Ann").await;
    instance.command("tp Ann 0.5 63 8.5");
    for item in items {
        instance.command(&format!("give Ann {item} 1"));
    }
    let ids: Vec<i32> = items.iter().map(|name| item(name)).collect();
    let holds = |s: &Seen| has_all(s, &ids);
    let got = seen_until(&mut ann, |got| got.iter().any(holds)).await;
    assert!(got.iter().any(holds), "{got:?}");
    ann
}

/// What the client sees until a thing is shown.
async fn shown(client: &mut TestClient) -> Vec<Other> {
    others_until(client, |got| thing(got).is_some()).await
}

#[tokio::test]
async fn an_arrow_in_the_ground_is_there_after_a_restart_and_is_picked_up() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir.path().join("world"));
    let instance = start(&config, "stone").await;
    let mut shooter = ann(&instance, &["bow", "arrow"]).await;
    shoot(&mut shooter, DOWN, 600).await;
    // She leaves before the arrow stops shaking, when it could be picked up.
    let got = shown(&mut shooter).await;
    let (uuid, _) = thing(&got).expect("the arrow is shown");
    leaves(&instance, &mut shooter, "Ann").await;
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
    let got = shown(&mut thrower).await;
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
    let got = shown(&mut thrower).await;
    let (uuid, _) = thing(&got).expect("the trident is shown");
    leaves(&instance, &mut thrower, "Ann").await;
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let mut bob = Player::new(joined(&instance, "Bob").await);
    let got = comes_back(&instance, &mut bob.client, "Bob").await;
    let at = position_of(&got, uuid).expect("the trident is saved");
    instance.command(&format!("tp Bob {} {} {}", at.0, at.1, at.2));
    let there = |s: &Seen| matches!(s, Seen::Teleport { .. });
    let got = seen_until(&mut bob.client, |got| got.iter().any(there)).await;
    assert!(got.iter().any(there), "{got:?}");
    bob.take(got);
    // It is Ann's.
    bob.stays(1_000, |b| held(b, "trident") == 0).await;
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
    shown(&mut shooter).await;
    leaves(&instance, &mut shooter, "Ann").await;
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut bob = Player::new(joined(&instance, "Bob").await);
    instance.command("tp Bob 0.5 63 8.5");
    bob.until(|b| held(b, "tipped_arrow") == 1).await;
    instance.shutdown().await;
}

/// An arrow in the floor `z` blocks south as vanilla writes it.
fn vanilla_arrow(uuid: Uuid, z: f64) -> NbtCompound {
    let item = NbtCompound::new()
        .with("id", Nbt::String("minecraft:arrow".into()))
        .with("count", Nbt::Int(1));
    NbtCompound::new()
        .with("id", Nbt::String("minecraft:arrow".into()))
        .with("UUID", uuid_tag(uuid))
        .with("Pos", doubles([0.5, 63.0, z]))
        .with("inGround", Nbt::Byte(1))
        .with("pickup", Nbt::Byte(1))
        .with("life", Nbt::Short(38))
        .with("item", Nbt::Compound(item))
}

#[tokio::test]
async fn an_arrow_of_an_anvil_world_is_picked_up_and_one_that_stays_is_written_as_vanilla_does() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    let instance = start(&config, "stone").await;
    let mut first = joined(&instance, "Ann").await;
    first.others_in(Duration::from_secs(1)).await.unwrap();
    instance.shutdown().await;

    let folder = WorldFolder::new(&path);
    let (taken, kept) = (Uuid::from_u128(0x1124), Uuid::from_u128(0x2248));
    let arrows = [vanilla_arrow(taken, 8.5), vanilla_arrow(kept, 12.5)];
    write(&path, &arrows);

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
