//! Loose entities, blocks in the air, boats, minecarts and projectiles that a world holds
//! without gravity keep their height, when they load and after they were saved again.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::entity::{Entity, EntityChunk};
use orewyn::tools::testclient::Other;
use orewyn::wire::{Nbt, NbtCompound, NbtList};

use crate::common::building::{joined, start};
use crate::saved_entities::{comes_back, config, seen, version};
use crate::saved_looks::described;

/// An entity without gravity, high enough to fall, and too far from the spawn for a
/// player to pick it up.
fn floating(id: &str, x: f64, z: f64) -> NbtCompound {
    // An item and an orb load only with a UUID.
    let uuid = vec![0x2195, 0, 0, id.len().try_into().unwrap()];
    let pos = [x, 66.0, z].map(Nbt::Double).to_vec();
    NbtCompound::new()
        .with("id", Nbt::String(format!("minecraft:{id}")))
        .with("UUID", Nbt::IntArray(uuid))
        .with("Pos", Nbt::List(NbtList::new(pos).unwrap()))
        .with("NoGravity", Nbt::Byte(1))
}

#[tokio::test]
async fn what_is_saved_without_gravity_keeps_its_height() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann).await;
    instance.shutdown().await;

    let diamond = NbtCompound::new()
        .with("id", Nbt::String("minecraft:diamond".into()))
        .with("count", Nbt::Int(1));
    let sand = NbtCompound::new().with("Name", Nbt::String("minecraft:sand".into()));
    let item = floating("item", 4.5, 12.5).with("Item", Nbt::Compound(diamond));
    // The second stack merges into the first, which still floats afterwards.
    let twin = item
        .clone()
        .with("UUID", Nbt::IntArray(vec![0x2195, 0, 1, 0]));
    let entities = [
        item,
        twin,
        floating("experience_orb", 6.5, 12.5).with("Value", Nbt::Short(3)),
        floating("falling_block", 8.5, 12.5).with("BlockState", Nbt::Compound(sand)),
        floating("tnt", 10.5, 12.5).with("fuse", Nbt::Short(30_000)),
        floating("oak_boat", 12.5, 9.5),
        floating("minecart", 12.5, 6.5),
        floating("arrow", 2.5, 12.5),
        floating("snowball", 14.5, 12.5),
    ];
    let count = entities.len() - 1;
    let chunk = EntityChunk {
        data_version: Some(version()),
        entities: entities.iter().map(Entity::decode).collect(),
        extra: NbtCompound::new(),
    };
    let folder = WorldFolder::new(&path);
    let mut regions = folder.entities("minecraft:overworld", true).unwrap();
    chunk.save(&mut regions, 0, 0, 0).unwrap();
    drop(regions);

    // The second start reads what the first one saved.
    for _ in 0..2 {
        let instance = start(&config, "stone").await;
        let mut ann = joined(&instance, "Ann").await;
        seen(&mut ann).await;
        // By now one that falls has landed, and leaving saves where it is.
        let got = comes_back(&instance, &mut ann, "Ann").await;
        let spawned: Vec<(i32, f64)> = got
            .iter()
            .filter_map(|o| match o {
                Other::Spawned { id, position, .. } => Some((*id, position.1)),
                _ => None,
            })
            .collect();
        assert_eq!(spawned.len(), count, "{got:?}");
        let floats = (5, EntityDataValue::Boolean { value: true });
        for (id, y) in spawned {
            let of = described(&got, id);
            assert!((y - 66.0).abs() < 0.01, "entity {id} is at {y}: {of:?}");
            assert!(of.contains(&floats), "entity {id}: {of:?}");
        }
        instance.shutdown().await;
    }
}
