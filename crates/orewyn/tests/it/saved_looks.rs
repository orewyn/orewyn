//! The mobs of a vanilla world show their colours, variants and names, and those without
//! gravity stay up, when they load and after they were saved again.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::path::Path;

use orewyn::instance::Instance;
use orewyn::protocol::VarInt;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::entity::{Entity, EntityChunk};
use orewyn::tools::testclient::{Other, TestClient};
use orewyn::wire::{Nbt, NbtCompound, NbtList};
use uuid::Uuid;

use crate::common::building::{joined, start};
use crate::saved_entities::{appeared, comes_back, config, seen, version};

const SHEEP: Uuid = Uuid::from_u128(0x1123_0001);
const COW: Uuid = Uuid::from_u128(0x1123_0002);
const PIG: Uuid = Uuid::from_u128(0x1123_0003);

/// A mob as vanilla writes it.
fn mob(kind: &str, uuid: Uuid, x: f64) -> NbtCompound {
    let ints = uuid.as_bytes().as_chunks::<4>().0;
    let ints: Vec<i32> = ints.iter().map(|p| i32::from_be_bytes(*p)).collect();
    let pos = [x, 63.0, 5.5].map(Nbt::Double).to_vec();
    NbtCompound::new()
        .with("id", Nbt::String(format!("minecraft:{kind}")))
        .with("UUID", Nbt::IntArray(ints))
        .with("Pos", Nbt::List(NbtList::new(pos).unwrap()))
        .with("PersistenceRequired", Nbt::Byte(1))
}

/// What the client was told of the data of the entity `id`.
pub fn described(of: &[Other], id: i32) -> Vec<(u8, EntityDataValue)> {
    of.iter()
        .filter_map(|o| match o {
            Other::Described { id: of, values } if *of == id => Some(values.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

async fn check(instance: &Instance, client: &mut TestClient) {
    let got = comes_back(instance, client, "Ann").await;
    let sheep = appeared(&got, SHEEP).expect("the sheep loads").0;
    let cow = appeared(&got, COW).expect("the cow loads").0;
    // Red is 14, and 0x10 is shorn.
    let coat = (18, EntityDataValue::Byte { value: 0x1e });
    assert!(described(&got, sheep).contains(&coat), "{got:?}");
    let cow = described(&got, cow);
    let cold = EntityDataValue::CowVariant { value: VarInt(0) };
    assert!(cow.contains(&(18, cold)), "{cow:?}");
    let named = |v: &(u8, EntityDataValue)| {
        matches!(v, (2, EntityDataValue::OptionalComponent { value: Some(name) })
            if format!("{name:?}").contains("Bella"))
    };
    assert!(cow.iter().any(named), "{cow:?}");
}

/// Puts mobs into the first chunk of the world at `path`.
fn write(path: &Path, mobs: &[NbtCompound]) {
    let chunk = EntityChunk {
        data_version: Some(version()),
        entities: mobs.iter().map(Entity::decode).collect(),
        extra: NbtCompound::new(),
    };
    let folder = WorldFolder::new(path);
    let mut regions = folder.entities("minecraft:overworld", true).unwrap();
    chunk.save(&mut regions, 0, 0, 0).unwrap();
}

#[tokio::test]
async fn a_client_sees_the_colour_variant_and_name_of_a_saved_mob() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann).await;
    instance.shutdown().await;

    let sheep = mob("sheep", SHEEP, 4.5)
        .with("Color", Nbt::Byte(14))
        .with("Sheared", Nbt::Byte(1));
    let cow = mob("cow", COW, 6.5)
        .with("variant", Nbt::String("minecraft:cold".into()))
        .with("CustomName", Nbt::String("Bella".into()));
    write(&path, &[sheep, cow]);

    // The second start reads what the first one saved.
    for _ in 0..2 {
        let instance = start(&config, "stone").await;
        let mut ann = joined(&instance, "Ann").await;
        check(&instance, &mut ann).await;
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_saved_mob_without_gravity_keeps_its_height() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann).await;
    instance.shutdown().await;

    let high = [4.5, 66.0, 5.5].map(Nbt::Double).to_vec();
    let pig = mob("pig", PIG, 4.5)
        .with("Pos", Nbt::List(NbtList::new(high).unwrap()))
        .with("NoGravity", Nbt::Byte(1));
    write(&path, &[pig]);

    // The second start reads what the first one saved.
    for _ in 0..2 {
        let instance = start(&config, "stone").await;
        let mut ann = joined(&instance, "Ann").await;
        seen(&mut ann).await;
        // By now a mob that falls has landed, and leaving saves where it is.
        let got = comes_back(&instance, &mut ann, "Ann").await;
        let (id, _, (_, y, _)) = appeared(&got, PIG).expect("the pig loads");
        assert!((y - 66.0).abs() < 0.01, "the pig is at {y}");
        let floats = (5, EntityDataValue::Boolean { value: true });
        assert!(described(&got, id).contains(&floats), "{got:?}");
        instance.shutdown().await;
    }
}
