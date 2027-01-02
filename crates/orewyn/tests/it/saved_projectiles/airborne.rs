//! The clouds of lingering potions and firework rockets are saved with their chunks (ADR-2866):
//! they are there after a restart.

use crate::common::clock::InGame;
use crate::common::scene;
use std::time::Duration;

use orewyn::protocol::generated::types::{BlockFace, InteractionHand};
use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::entity::EntityChunk;
use orewyn::tools::testclient::{Effected, Other, TestClient};
use orewyn::wire::{Nbt, NbtCompound};
use uuid::Uuid;

use super::{comes_back, config, position_of, thing};
use crate::common::building::{HOTBAR, joined};
use crate::common::worlds::{entity_kind, others_until, until};
use crate::potions::hold;
use crate::saved_entities::{DIMENSION, doubles, uuid_tag, version, write};

/// The ID of speed in vanilla's mob effect registry.
const SPEED: i32 = 0;

/// The ticks of speed that `got` says a player has now.
fn speed(got: &[Effected]) -> Option<i32> {
    got.iter().find_map(|e| match e {
        Effected::Started {
            effect: SPEED,
            duration,
            ..
        } => Some(*duration),
        _ => None,
    })
}

/// What `got` says of a player's effects, up to the first speed.
async fn effected(client: &mut TestClient) -> Vec<Effected> {
    let read = async |c: &mut TestClient, time| c.effected_for(time).await;
    until(client, read, |got| speed(got).is_some()).await
}

fn spawned_id(got: &[Other], uuid: Uuid) -> Option<i32> {
    got.iter().find_map(|o| match o {
        Other::Spawned { id, uuid: u, .. } if *u == uuid => Some(*id),
        _ => None,
    })
}

fn gone(got: &[Other], id: i32) -> bool {
    got.iter()
        .any(|o| matches!(o, Other::Removed(gone) if gone.contains(&id)))
}

fn removed(got: &[Other], uuid: Uuid) -> bool {
    spawned_id(got, uuid).is_some_and(|id| gone(got, id))
}

#[tokio::test]
async fn a_lingering_cloud_is_there_after_a_restart_and_gives_its_effect() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir.path().join("world"));
    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::teleport(&instance, "Ann", [0.5, 63.0, 8.5]);
    hold(&instance, &mut ann, HOTBAR, "lingering_potion", "swiftness").await;
    ann.use_item(InteractionHand::MainHand, (0.0, 90.0), 1)
        .await
        .unwrap();
    let cloud = entity_kind("area_effect_cloud");
    let found = |of: &[Other]| {
        of.iter().find_map(|o| match o {
            Other::Spawned { kind, uuid, .. } if *kind == cloud => Some(*uuid),
            _ => None,
        })
    };
    let got = others_until(&mut ann, |of| found(of).is_some()).await;
    // She leaves before it gives anything, so that it has its whole radius.
    scene::teleport(&instance, "Ann", [1000.0, 63.0, 0.0]);
    let uuid = found(&got).expect("the cloud is shown");
    ann.others_in(Duration::from_secs(1)).await.unwrap();
    instance.shutdown().await;

    let instance = scene::start(&config, "stone").await;
    let mut bob = joined(&instance, "Bob").await;
    let got = comes_back(&instance, &mut bob, "Bob").await;
    let at = position_of(&got, uuid).expect("the cloud is saved");
    scene::teleport(&instance, "Bob", at.into());
    let got = effected(&mut bob).await;
    assert_eq!(speed(&got), Some(900), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_rocket_in_flight_is_there_after_a_restart_and_burns_out() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir.path().join("world"));
    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::teleport(&instance, "Ann", [0.5, 63.0, 8.5]);
    scene::stack(
        &instance,
        "Ann",
        "firework_rocket[fireworks={flight_duration:10}] 1",
    );
    ann.others_in(Duration::from_millis(600)).await.unwrap();
    ann.use_item_on([0, 62, 10], BlockFace::Up, 1)
        .await
        .unwrap();
    let got = others_until(&mut ann, |of| thing(of).is_some()).await;
    let (uuid, start_at) = thing(&got).expect("the rocket is shown");
    instance.shutdown().await;
    let instance = scene::start(&config, "stone").await;
    let mut bob = joined(&instance, "Bob").await;
    let mut got = comes_back(&instance, &mut bob, "Bob").await;
    // It may have burnt out already on a busy machine.
    if !removed(&got, uuid) {
        let id = spawned_id(&got, uuid).expect("the rocket is saved");
        got.extend(others_until(&mut bob, |of| gone(of, id)).await);
    }
    let at = position_of(&got, uuid).expect("the rocket is saved");
    assert!(at.1 > start_at.1, "it has risen: {at:?}");
    assert!(removed(&got, uuid), "it burns out: {got:?}");
    instance.shutdown().await;
}

/// A cloud of swiftness `z` blocks south as vanilla writes it.
fn vanilla_cloud(uuid: Uuid, z: f64) -> NbtCompound {
    let contents = NbtCompound::new().with("potion", Nbt::String("minecraft:swiftness".into()));
    NbtCompound::new()
        .with("id", Nbt::String("minecraft:area_effect_cloud".into()))
        .with("UUID", uuid_tag(uuid))
        .with("Pos", doubles([0.5, 63.0, z]))
        .with("Age", Nbt::Int(20))
        .with("Duration", Nbt::Int(600))
        .with("WaitTime", Nbt::Int(10))
        .with("ReapplicationDelay", Nbt::Int(20))
        .with("Radius", Nbt::Float(3.0))
        .with("potion_contents", Nbt::Compound(contents))
        .with("potion_duration_scale", Nbt::Float(0.25))
}

#[tokio::test]
async fn a_cloud_of_an_anvil_world_runs_and_is_written_as_vanilla_does() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    let instance = scene::start(&config, "stone").await;
    let mut first = joined(&instance, "Ann").await;
    first.others_in(Duration::from_secs(1)).await.unwrap();
    instance.shutdown().await;
    write(&path, &[vanilla_cloud(Uuid::from_u128(0x2866), 8.5)]);

    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::teleport(&instance, "Ann", [0.5, 63.0, 8.5]);
    let got = effected(&mut ann).await;
    assert_eq!(speed(&got), Some(900), "{got:?}");
    instance.shutdown().await;

    let folder = WorldFolder::new(&path);
    let mut regions = folder.entities(DIMENSION, false).unwrap();
    let chunk = EntityChunk::load(&mut regions, 0, 0, version())
        .unwrap()
        .expect("the cloud stays");
    let extra = &chunk.entities[0].extra;
    assert!(
        matches!(extra.get("Age"), Some(Nbt::Int(a)) if *a > 20),
        "{extra:?}"
    );
    assert!(extra.get("potion_contents").is_some(), "{extra:?}");
}
