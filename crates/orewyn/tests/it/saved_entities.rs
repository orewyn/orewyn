//! The entities of a world are saved with their chunks (ADR i1036): they are there after the
//! chunk unloads and loads again, and after a restart.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::kernel::EntityOp;
use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::entity::{Entity, EntityChunk};
use orewyn::tools::testclient::{Other, TestClient};
use orewyn::vanilla::progress::DATA_VERSION;
use orewyn::wire::{Nbt, NbtCompound};
use uuid::Uuid;

use crate::common::building::{item, joined, start, world};
use crate::common::inventory::Player;

const DIMENSION: &str = "minecraft:overworld";
const COW: Uuid = Uuid::from_u128(0x1036);

fn version() -> i32 {
    i32::try_from(DATA_VERSION).unwrap()
}

/// A stone world on disk whose chunks leave soon.
fn config(dir: &Path) -> String {
    world("creative", 0.5, Some(dir)).replace(
        "view-distance = 2\n",
        "view-distance = 2\nunload-delay = 10\n",
    )
}

async fn seen(client: &mut TestClient) -> Vec<Other> {
    client.others_for(Duration::from_secs(2)).await.unwrap()
}

/// What a client sees when it leaves the spawn and returns: the entities of chunks that it
/// holds from its join are told of while it joins.
async fn comes_back(instance: &Instance, client: &mut TestClient, name: &str) -> Vec<Other> {
    instance.command(&format!("tp {name} 1000 63 0"));
    seen(client).await;
    instance.command(&format!("tp {name} 0.5 63 0.5"));
    seen(client).await
}

/// Where an entity of this UUID appeared, and its ID and type.
fn appeared(of: &[Other], uuid: Uuid) -> Option<(i32, i32, (f64, f64, f64))> {
    of.iter().find_map(|o| match o {
        Other::Spawned {
            id,
            uuid: u,
            kind,
            position,
            ..
        } if *u == uuid => Some((*id, *kind, *position)),
        _ => None,
    })
}

fn spawn_cow(instance: &Instance) {
    instance.entity(EntityOp::Spawn {
        world: "orewyn:world".into(),
        uuid: COW,
        kind: "cow".into(),
        data: 0,
        position: [3.5, 63.0, 3.5],
    });
}

#[tokio::test]
async fn a_mob_is_there_after_its_chunk_unloads_and_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir.path().join("world"));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    spawn_cow(&instance);
    let first = appeared(&seen(&mut ann).await, COW).expect("the cow is shown");

    instance.command("tp Ann 1000 63 0");
    let away = seen(&mut ann).await;
    let gone = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&first.0));
    assert!(away.iter().any(gone), "{away:?}");
    instance.command("tp Ann 0.5 63 0.5");
    let back = appeared(&seen(&mut ann).await, COW).expect("the cow loads again");
    assert_eq!((back.1, back.2), (first.1, first.2));
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let again =
        appeared(&comes_back(&instance, &mut ann, "Ann").await, COW).expect("the cow is saved");
    assert_eq!((again.1, again.2), (first.1, first.2));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dropped_stack_is_there_after_a_restart_and_is_picked_up() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir.path().join("world"));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // A creative client drops what it sets outside of its inventory.
    ann.set_creative_stack(-1, item("diamond"), 3, Vec::new())
        .await
        .unwrap();
    let got = seen(&mut ann).await;
    let dropped = got.iter().find_map(|o| match o {
        Other::Spawned { uuid, .. } => Some(*uuid),
        _ => None,
    });
    let uuid = dropped.expect("the item is shown");
    instance.command("tp Ann 1000 63 0");
    seen(&mut ann).await;
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Bob").await);
    let got = comes_back(&instance, &mut ann.client, "Bob").await;
    let (_, _, at) = appeared(&got, uuid).expect("the item is saved");
    instance.command("gamemode survival Bob");
    instance.command(&format!("tp Bob {} {} {}", at.0, at.1, at.2));
    ann.wait(2000).await;
    let diamonds = ann.own.slots.iter().filter(|s| s.1.item == item("diamond"));
    assert_eq!(diamonds.map(|s| s.1.count).sum::<i32>(), 3, "{:?}", ann.own);
    instance.shutdown().await;
}

/// A pig as vanilla writes it, with a key that orewyn does not type.
fn vanilla_pig(uuid: Uuid) -> Entity {
    let ints = uuid.as_bytes().as_chunks::<4>().0;
    let ints: Vec<i32> = ints.iter().map(|p| i32::from_be_bytes(*p)).collect();
    let doubles = |v: [f64; 3]| {
        let items = v.map(Nbt::Double).to_vec();
        Nbt::List(orewyn::wire::NbtList::new(items).unwrap())
    };
    let nbt = NbtCompound::new()
        .with("id", Nbt::String("minecraft:pig".into()))
        .with("UUID", Nbt::IntArray(ints))
        .with("Pos", doubles([5.5, 63.0, 5.5]))
        .with("PersistenceRequired", Nbt::Byte(1))
        .with("Health", Nbt::Float(3.0))
        .with("Age", Nbt::Int(-20_000));
    Entity::decode(&nbt)
}

fn stored(world: &Path) -> Vec<Entity> {
    let folder = WorldFolder::new(world);
    let mut regions = folder.entities(DIMENSION, false).unwrap();
    let version = version();
    let around = (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z)));
    around
        .filter_map(|(x, z)| EntityChunk::load(&mut regions, x, z, version).unwrap())
        .flat_map(|c| c.entities)
        .collect()
}

#[tokio::test]
async fn an_entity_of_an_anvil_world_loads_and_keeps_what_orewyn_does_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann).await;
    instance.shutdown().await;

    let uuid = Uuid::from_u128(0x0191);
    let folder = WorldFolder::new(&path);
    let chunk = EntityChunk {
        data_version: Some(version()),
        entities: vec![vanilla_pig(uuid)],
        extra: NbtCompound::new(),
    };
    let mut regions = folder.entities(DIMENSION, true).unwrap();
    chunk.save(&mut regions, 0, 0, 0).unwrap();
    drop(regions);

    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let got = comes_back(&instance, &mut ann, "Ann").await;
    let pig = appeared(&got, uuid).expect("the pig loads");
    // It may have strolled since it loaded, as a vanilla pig does.
    let (x, z) = (pig.2.0, pig.2.2);
    assert!((x - 5.5).hypot(z - 5.5) < 16.0, "{pig:?}");
    instance.shutdown().await;
    let saved = stored(&path);
    assert_eq!(saved.len(), 1, "{saved:?}");
    assert_eq!(saved[0].id.as_deref(), Some("minecraft:pig"));
    assert_eq!(saved[0].extra.get("Health"), Some(&Nbt::Float(3.0)));
    // It grew while it was loaded, and is a baby still.
    let age = saved[0].extra.get("Age");
    assert!(
        matches!(age, Some(Nbt::Int(age)) if (-19_999..0).contains(age)),
        "{age:?}"
    );
}

fn spawn_far_cow(instance: &Instance) {
    instance.entity(EntityOp::Spawn {
        world: "orewyn:world".into(),
        uuid: COW,
        kind: "cow".into(),
        data: 0,
        position: [1000.5, 63.0, 1000.5],
    });
}

#[tokio::test]
async fn a_mob_spawned_in_a_chunk_that_is_not_loaded_is_there_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir.path().join("world"));
    let instance = start(&config, "stone").await;
    spawn_far_cow(&instance);
    // Time for a tick to spawn it, and not for its chunk to load by itself each time: the
    // stop loads what is left.
    tokio::time::sleep(Duration::from_millis(200)).await;
    instance.shutdown().await;
    let saved = WorldFolder::new(dir.path().join("world")).entities(DIMENSION, false);
    let saved = EntityChunk::load(&mut saved.unwrap(), 62, 62, version()).unwrap();
    assert!(saved.is_some_and(|c| !c.entities.is_empty()), "the stop saves it");

    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("tp Ann 1000 63 1000");
    appeared(&seen(&mut ann).await, COW).expect("the cow is saved");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_mob_teleported_to_a_chunk_that_is_not_loaded_is_saved_while_the_instance_runs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    spawn_cow(&instance);
    appeared(&seen(&mut ann).await, COW).expect("the cow is shown");
    instance.command(&format!("tp {COW} 1000 63 1000"));

    // Its chunk loads for it, is saved and leaves again.
    let saved = || {
        let mut regions = WorldFolder::new(&path).entities(DIMENSION, false).ok()?;
        EntityChunk::load(&mut regions, 62, 62, version()).ok()?
    };
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    while saved().is_none_or(|c| c.entities.is_empty()) {
        assert!(tokio::time::Instant::now() < deadline, "the cow is not saved");
        ann.others_for(Duration::from_millis(500)).await.unwrap();
    }
    instance.shutdown().await;
}
