//! The display and interaction entities that another program wrote are shown with their
//! saved looks, and an interaction keeps who clicked it.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::path::Path;
use std::time::Duration;

use orewyn::protocol::VarInt;
use orewyn::protocol::generated::types::{EntityDataValue, InteractionHand};
use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::entity::{Entity, EntityChunk};
use orewyn::wire::{Nbt, NbtCompound, NbtList};
use uuid::Uuid;

use crate::common::building::{item, joined, start, state};
use crate::saved_entities::{appeared, comes_back, config, seen, version};

const BLOCK: Uuid = Uuid::from_u128(0x1126_0001);
const ITEM: Uuid = Uuid::from_u128(0x1126_0002);
const TEXT: Uuid = Uuid::from_u128(0x1126_0003);
const BOX: Uuid = Uuid::from_u128(0x1126_0004);

fn string(v: &str) -> Nbt {
    Nbt::String(v.to_owned())
}

fn floats(v: &[f32]) -> Nbt {
    let items = v.iter().copied().map(Nbt::Float).collect();
    Nbt::List(NbtList::new(items).unwrap())
}

fn ints(uuid: Uuid) -> Vec<i32> {
    let parts = uuid.as_bytes().as_chunks::<4>().0;
    parts.iter().map(|p| i32::from_be_bytes(*p)).collect()
}

/// An entity as vanilla writes it.
fn entity(kind: &str, uuid: Uuid, x: f64) -> NbtCompound {
    let pos = [x, 63.0, 3.5].map(Nbt::Double).to_vec();
    NbtCompound::new()
        .with("id", string(&format!("minecraft:{kind}")))
        .with("UUID", Nbt::IntArray(ints(uuid)))
        .with("Pos", Nbt::List(NbtList::new(pos).unwrap()))
}

fn entities() -> Vec<NbtCompound> {
    let turn = NbtCompound::new()
        .with("translation", floats(&[0.0, 1.0, 0.0]))
        .with("scale", floats(&[2.0, 2.0, 2.0]));
    let light = NbtCompound::new()
        .with("block", Nbt::Int(15))
        .with("sky", Nbt::Int(1));
    let diamond = NbtCompound::new()
        .with("id", string("minecraft:diamond"))
        .with("count", Nbt::Int(1));
    vec![
        entity("block_display", BLOCK, 2.5)
            .with("block_state", string("minecraft:gold_block"))
            .with("transformation", Nbt::Compound(turn))
            .with("billboard", string("center"))
            .with("brightness", Nbt::Compound(light)),
        entity("item_display", ITEM, 3.5)
            .with("item", Nbt::Compound(diamond))
            .with("item_display", string("ground")),
        entity("text_display", TEXT, 4.5)
            .with("text", string("Welcome"))
            .with("shadow", Nbt::Byte(1))
            .with("alignment", string("right")),
        entity("interaction", BOX, 1.5)
            .with("width", Nbt::Float(1.5))
            .with("height", Nbt::Float(2.0))
            .with("response", Nbt::Byte(1)),
    ]
}

fn save(path: &Path) {
    let chunk = EntityChunk {
        data_version: Some(version()),
        entities: entities().iter().map(Entity::decode).collect(),
        extra: NbtCompound::new(),
    };
    let folder = WorldFolder::new(path);
    let mut regions = folder.entities("minecraft:overworld", true).unwrap();
    chunk.save(&mut regions, 0, 0, 0).unwrap();
}

/// The stored entity of this UUID.
fn stored(path: &Path, uuid: Uuid) -> NbtCompound {
    let folder = WorldFolder::new(path);
    let mut regions = folder.entities("minecraft:overworld", true).unwrap();
    let chunk = EntityChunk::load(&mut regions, 0, 0, version()).unwrap();
    let want = Nbt::IntArray(ints(uuid));
    let mut all = chunk.unwrap().entities.into_iter().map(|e| e.encode());
    all.find(|e| e.get("UUID") == Some(&want)).expect("saved")
}

#[tokio::test]
async fn a_client_sees_the_displays_of_a_vanilla_world_and_clicks_its_interaction() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann).await;
    instance.shutdown().await;
    save(&path);

    // The second start reads what the first one saved.
    for round in 0..2 {
        let instance = start(&config, "stone").await;
        let mut ann = joined(&instance, "Ann").await;
        let got = comes_back(&instance, &mut ann, "Ann").await;
        let shown = |uuid| {
            let id = appeared(&got, uuid).expect("it loads").0;
            let values: Vec<(u8, EntityDataValue)> = crate::saved_looks::described(&got, id);
            (id, values)
        };
        let block = shown(BLOCK).1;
        let gold = i32::try_from(state("gold_block").unwrap()).unwrap();
        for want in [
            (
                23,
                EntityDataValue::BlockState {
                    value: VarInt(gold),
                },
            ),
            (15, EntityDataValue::Byte { value: 3 }),
            (
                16,
                EntityDataValue::Int {
                    value: VarInt(15 << 4 | 1 << 20),
                },
            ),
        ] {
            assert!(block.contains(&want), "{want:?} in {block:?}");
        }
        assert!(block.iter().any(|v| v.0 == 12), "the scale: {block:?}");
        let held = shown(ITEM).1;
        let diamond = item("diamond").to_string();
        let stack = held.iter().find(|v| v.0 == 23).map(|v| format!("{v:?}"));
        assert!(stack.is_some_and(|s| s.contains(&diamond)), "{held:?}");
        assert!(
            held.contains(&(24, EntityDataValue::Byte { value: 7 })),
            "{held:?}"
        );
        let text = shown(TEXT).1;
        let words = text.iter().find(|v| v.0 == 23).map(|v| format!("{v:?}"));
        assert!(words.is_some_and(|w| w.contains("Welcome")), "{text:?}");
        assert!(
            text.contains(&(27, EntityDataValue::Byte { value: 17 })),
            "{text:?}"
        );
        let (hit, size) = shown(BOX);
        for want in [
            (8, EntityDataValue::Float { value: 1.5 }),
            (9, EntityDataValue::Float { value: 2.0 }),
            (10, EntityDataValue::Boolean { value: true }),
        ] {
            assert!(size.contains(&want), "{want:?} in {size:?}");
        }
        // Beyond the range of the client, within what the server allows.
        instance.command("tp Ann 6 63 3.5");
        ann.others_for(Duration::from_secs(1)).await.unwrap();
        if round == 0 {
            ann.use_entity(hit, InteractionHand::MainHand)
                .await
                .unwrap();
        } else {
            ann.attack(hit).await.unwrap();
        }
        ann.others_for(Duration::from_secs(1)).await.unwrap();
        instance.shutdown().await;
        let saved = stored(&path, BOX);
        let key = if round == 0 { "interaction" } else { "attack" };
        let click = saved.get(key).and_then(Nbt::as_compound);
        let player = click.and_then(|c| c.get("player"));
        assert!(matches!(player, Some(Nbt::IntArray(_))), "{saved:?}");
    }
}
