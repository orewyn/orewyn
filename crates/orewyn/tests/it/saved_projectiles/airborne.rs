//! The clouds of lingering potions and firework rockets are saved with their chunks (ADR-2866):
//! they are there after a restart.

use crate::common::clock::InGame;
use std::time::Duration;

use orewyn::protocol::generated::types::{BlockFace, InteractionHand};
use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::entity::EntityChunk;
use orewyn::tools::testclient::{Effected, Other};
use orewyn::wire::{Nbt, NbtCompound};
use uuid::Uuid;

use super::{comes_back, config, position_of, thing};
use crate::common::building::{HOTBAR, joined, start};
use crate::common::worlds::entity_kind;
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

fn removed(got: &[Other], uuid: Uuid) -> bool {
    let id = got.iter().find_map(|o| match o {
        Other::Spawned { id, uuid: u, .. } if *u == uuid => Some(*id),
        _ => None,
    });
    id.is_some_and(|id| {
        got.iter()
            .any(|o| matches!(o, Other::Removed(gone) if gone.contains(&id)))
    })
}

#[tokio::test]
async fn a_lingering_cloud_is_there_after_a_restart_and_gives_its_effect() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir.path().join("world"));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("tp Ann 0.5 63 8.5");
    hold(&instance, &mut ann, HOTBAR, "lingering_potion", "swiftness").await;
    ann.use_item(InteractionHand::MainHand, (0.0, 90.0), 1)
        .await
        .unwrap();
    let got = ann.others_in(Duration::from_millis(200)).await.unwrap();
    // She leaves before it gives anything, so that it has its whole radius.
    instance.command("tp Ann 1000 63 0");
    let cloud = entity_kind("area_effect_cloud");
    let uuid = got.iter().find_map(|o| match o {
        Other::Spawned { kind, uuid, .. } if *kind == cloud => Some(*uuid),
        _ => None,
    });
    let uuid = uuid.expect("the cloud is shown");
    ann.others_in(Duration::from_secs(1)).await.unwrap();
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut bob = joined(&instance, "Bob").await;
    let got = comes_back(&instance, &mut bob, "Bob").await;
    let at = position_of(&got, uuid).expect("the cloud is saved");
    instance.command(&format!("tp Bob {} {} {}", at.0, at.1, at.2));
    let got = bob.effected_in(Duration::from_millis(1500)).await.unwrap();
    assert_eq!(speed(&got), Some(900), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_rocket_in_flight_is_there_after_a_restart_and_burns_out() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir.path().join("world"));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("tp Ann 0.5 63 8.5");
    instance.command("give Ann firework_rocket[fireworks={flight_duration:10}] 1");
    ann.others_in(Duration::from_millis(600)).await.unwrap();
    ann.use_item_on([0, 62, 10], BlockFace::Up, 1)
        .await
        .unwrap();
    let got = ann.others_in(Duration::from_millis(300)).await.unwrap();
    let (uuid, start_at) = thing(&got).expect("the rocket is shown");
    instance.shutdown().await;
    let instance = start(&config, "stone").await;
    let mut bob = joined(&instance, "Bob").await;
    let mut got = comes_back(&instance, &mut bob, "Bob").await;
    got.extend(bob.others_in(Duration::from_secs(7)).await.unwrap());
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
    let instance = start(&config, "stone").await;
    let mut first = joined(&instance, "Ann").await;
    first.others_in(Duration::from_secs(1)).await.unwrap();
    instance.shutdown().await;
    write(&path, &[vanilla_cloud(Uuid::from_u128(0x2866), 8.5)]);

    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("tp Ann 0.5 63 8.5");
    let got = ann.effected_in(Duration::from_millis(1500)).await.unwrap();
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
