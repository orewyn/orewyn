//! The entities of a world are saved with their chunks (ADR-0448): they are there after the
//! chunk unloads and loads again, and after a restart.

use crate::common::clock::InGame;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::kernel::EntityOp;
use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::entity::{Entity, EntityChunk};
use orewyn::tools::testclient::{Other, TestClient};
use orewyn::vanilla::progress::DATA_VERSION;
use orewyn::wire::{Nbt, NbtCompound, NbtList};
use uuid::Uuid;

use crate::common::building::{item, joined, start, world};
use crate::common::inventory::Player;
use crate::common::scene;
use crate::common::worlds::others_until;

mod item_age;
mod unloaded;

pub(super) const DIMENSION: &str = "minecraft:overworld";
const COW: Uuid = Uuid::from_u128(0x1036);

pub(super) fn version() -> i32 {
    i32::try_from(DATA_VERSION).unwrap()
}

/// A stone world on disk whose chunks leave soon.
pub(super) fn config(dir: &Path) -> String {
    world("creative", 0.5, Some(dir)).replace(
        "view-distance = 2\n",
        "view-distance = 2\nunload-delay = 10\n",
    )
}

pub(super) async fn seen(client: &mut TestClient) -> Vec<Other> {
    client.others_in(Duration::from_secs(2)).await.unwrap()
}

/// Moves `name` along x at the spawn's height.
fn go(instance: &Instance, name: &str, x: f64) {
    let z = if x > 1.0 { 0.0 } else { 0.5 };
    scene::teleport(instance, name, [x, 63.0, z]);
}

/// What a client sees when it leaves the spawn and returns: the entities of chunks that it
/// holds from its join are told of while it joins.
pub(super) async fn comes_back(
    instance: &Instance,
    client: &mut TestClient,
    name: &str,
) -> Vec<Other> {
    go(instance, name, 1000.0);
    seen(client).await;
    go(instance, name, 0.5);
    seen(client).await
}

/// [`comes_back`], until the client is told of `uuid` again.
async fn comes_back_with(
    instance: &Instance,
    client: &mut TestClient,
    name: &str,
    uuid: Uuid,
) -> Vec<Other> {
    go(instance, name, 1000.0);
    seen(client).await;
    go(instance, name, 0.5);
    others_until(client, |got| appeared(got, uuid).is_some()).await
}

/// Where an entity of this UUID appeared, and its ID and type.
pub(super) fn appeared(of: &[Other], uuid: Uuid) -> Option<(i32, i32, (f64, f64, f64))> {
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

/// Makes the world of `config`: a first player joins it and leaves.
pub(super) async fn create(config: &str) {
    let instance = start(config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann).await;
    instance.shutdown().await;
}

/// A UUID as vanilla writes it.
pub(super) fn uuid_tag(uuid: Uuid) -> Nbt {
    let parts = uuid.as_bytes().as_chunks::<4>().0;
    Nbt::IntArray(parts.iter().map(|p| i32::from_be_bytes(*p)).collect())
}

/// A position as vanilla writes it.
pub(super) fn doubles(v: [f64; 3]) -> Nbt {
    Nbt::List(NbtList::new(v.map(Nbt::Double).to_vec()).unwrap())
}

/// Saves `entities` into the first chunk of the world at `path`.
pub(super) fn write(path: &Path, entities: &[NbtCompound]) {
    let chunk = EntityChunk {
        data_version: Some(version()),
        entities: entities.iter().map(Entity::decode).collect(),
        extra: NbtCompound::new(),
    };
    let folder = WorldFolder::new(path);
    let mut regions = folder.entities(DIMENSION, true).unwrap();
    chunk.save(&mut regions, 0, 0, 0).unwrap();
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
    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    spawn_cow(&instance);
    let shown = |got: &[Other]| appeared(got, COW).is_some();
    let first = appeared(&others_until(&mut ann, shown).await, COW).expect("the cow is shown");

    scene::teleport(&instance, "Ann", [1000.0, 63.0, 0.0]);
    let gone = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&first.0));
    let away = others_until(&mut ann, |got| got.iter().any(gone)).await;
    assert!(away.iter().any(gone), "{away:?}");
    // Time for its chunk to unload, which no client is told of.
    seen(&mut ann).await;
    scene::teleport(&instance, "Ann", [0.5, 63.0, 0.5]);
    let back = appeared(&others_until(&mut ann, shown).await, COW).expect("the cow loads again");
    assert_eq!((back.1, back.2), (first.1, first.2));
    instance.shutdown().await;

    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let got = comes_back_with(&instance, &mut ann, "Ann", COW).await;
    let again = appeared(&got, COW).expect("the cow is saved");
    assert_eq!((again.1, again.2), (first.1, first.2));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dropped_stack_is_there_after_a_restart_and_is_picked_up() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(&dir.path().join("world"));
    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // A creative client drops what it sets outside of its inventory.
    ann.set_creative_stack(-1, item("diamond"), 3, Vec::new())
        .await
        .unwrap();
    let item_of = |o: &Other| match o {
        Other::Spawned { uuid, .. } => Some(*uuid),
        _ => None,
    };
    let got = others_until(&mut ann, |got| got.iter().any(|o| item_of(o).is_some())).await;
    let dropped = got.iter().find_map(item_of);
    let uuid = dropped.expect("the item is shown");
    scene::teleport(&instance, "Ann", [1000.0, 63.0, 0.0]);
    seen(&mut ann).await;
    instance.shutdown().await;

    let instance = scene::start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Bob").await);
    let got = comes_back_with(&instance, &mut ann.client, "Bob", uuid).await;
    let (_, _, at) = appeared(&got, uuid).expect("the item is saved");
    scene::gamemode(&instance, "Bob", "survival");
    scene::teleport(&instance, "Bob", at.into());
    ann.until(|p| p.own.total(item("diamond")) == 3).await;
    let diamonds = ann.own.slots.iter().filter(|s| s.1.item == item("diamond"));
    assert_eq!(diamonds.map(|s| s.1.count).sum::<i32>(), 3, "{:?}", ann.own);
    instance.shutdown().await;
}

/// A pig as vanilla writes it, with a key that Orewyn does not type.
fn vanilla_pig(uuid: Uuid) -> NbtCompound {
    NbtCompound::new()
        .with("id", Nbt::String("minecraft:pig".into()))
        .with("UUID", uuid_tag(uuid))
        .with("Pos", doubles([5.5, 63.0, 5.5]))
        .with("PersistenceRequired", Nbt::Byte(1))
        .with("Health", Nbt::Float(3.0))
        .with("Age", Nbt::Int(-20_000))
}

pub(super) fn stored(world: &Path) -> Vec<Entity> {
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
    create(&config).await;

    let uuid = Uuid::from_u128(0x0191);
    write(&path, &[vanilla_pig(uuid)]);

    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let got = comes_back_with(&instance, &mut ann, "Ann", uuid).await;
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
