//! What the chunk packet carries, as the vanilla server 26.4.1 sends it.

#![expect(clippy::indexing_slicing, reason = "a test")]

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::protocol::{Nbt, NbtCompound, OptionalNbt, encode_to_vec};
use orewyn_shared::world::{
    BlockEntity, BlockPos, BlockRegistry, Chunk, ChunkPos, Dimension, Formats, HeightmapKind,
    SectionLight, Strategy,
};

use super::level_chunk;

const REPORT: &str = r#"{
  "minecraft:air": {"states": [{"id": 0, "default": true}]},
  "minecraft:water": {"states": [{"id": 1, "default": true}]},
  "minecraft:kelp": {"states": [{"id": 2, "default": true}]},
  "minecraft:kelp_plant": {"states": [{"id": 3, "default": true}]},
  "minecraft:seagrass": {"states": [{"id": 4, "default": true}]},
  "minecraft:tall_seagrass": {"states": [{"id": 5, "default": true}]},
  "minecraft:bubble_column": {"states": [{"id": 6, "default": true}]},
  "minecraft:lava": {"states": [{"id": 7, "default": true}]},
  "minecraft:oak_slab": {"properties": {"waterlogged": ["true","false"]}, "states": [
    {"id": 8, "properties": {"waterlogged": "true"}},
    {"id": 9, "default": true, "properties": {"waterlogged": "false"}}]}
}"#;

fn chunk() -> Chunk {
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 4 },
        biomes: Strategy::Biomes { global_bits: 1 },
    };
    Chunk::empty(ChunkPos { x: 0, z: 0 }, Dimension::OVERWORLD, formats, 0, 0)
}

#[test]
fn plants_that_stand_in_water_count_as_fluid() {
    let reg = BlockRegistry::from_report(REPORT).expect("test report");
    let mut c = chunk();
    for id in 1..=9_u32 {
        c.set_block(id.cast_signed(), Dimension::OVERWORLD.min_y, 0, id);
    }
    let packet = level_chunk(&c, Some(&reg)).expect("packet");
    let count =
        |at: usize| i16::from_be_bytes([packet.chunk.sections[at], packet.chunk.sections[at + 1]]);
    assert_eq!(count(0), 9, "blocks that are not air");
    assert_eq!(count(2), 8, "all but the dry slab hold a fluid");
}

#[test]
fn only_the_heightmaps_that_vanilla_sends_are_sent() {
    let mut c = chunk();
    for kind in HeightmapKind::ALL {
        c.heightmaps.set_map(kind, [1; 256]);
    }
    let packet = level_chunk(&c, None).expect("packet");
    let kinds: Vec<i32> = packet.chunk.heightmaps.iter().map(|h| h.kind.0).collect();
    let id = |k: HeightmapKind| i32::from(k as u8);
    assert_eq!(
        kinds,
        [
            id(HeightmapKind::WorldSurface),
            id(HeightmapKind::MotionBlocking),
            id(HeightmapKind::MotionBlockingNoLeaves),
        ]
    );
}

/// The sky light layers that the packet carries: (in the mask, bytes sent).
fn sky_sent(c: &Chunk) -> (Vec<bool>, usize) {
    let packet = level_chunk(c, None).expect("packet");
    let mask = packet.light.sky_y_mask.bytes();
    let bit = |i: usize| mask.get(i / 8).is_some_and(|b| b >> (i % 8) & 1 == 1);
    (
        (0..c.light.sky.len()).map(bit).collect(),
        packet.light.sky_updates.len(),
    )
}

#[test]
fn the_open_sky_above_the_terrain_is_not_sent() {
    let mut c = chunk();
    let layers = c.light.sky.len();
    c.light.make_mut().sky = vec![SectionLight::Uniform(15); layers];
    c.light.make_mut().block = vec![SectionLight::Uniform(0); layers];
    c.light.make_mut().sky[0] = SectionLight::Uniform(0);
    c.light.make_mut().sky[1] = SectionLight::Data(Arc::new([0x5F; 2048]));
    // Fully lit, but below a layer that is not: a client would read it from that layer.
    c.light.make_mut().sky[2] = SectionLight::Uniform(15);
    c.light.make_mut().sky[3] = SectionLight::Data(Arc::new([0xFF; 2048]));
    let (mask, sent) = sky_sent(&c);
    let mut want = vec![false; layers];
    want[1..4].fill(true);
    assert_eq!(mask, want);
    assert_eq!(sent, 3);

    c.light.make_mut().sky = vec![SectionLight::Uniform(15); layers];
    assert_eq!(sky_sent(&c), (vec![false; layers], 0), "a chunk of air");
}

#[test]
fn a_block_entity_is_sent_with_its_type_and_without_its_loot() {
    let types = [("minecraft:chest", 1), ("minecraft:mob_spawner", 9)];
    let types = types.map(|(n, id)| (n.to_owned(), id)).into();
    let reg = BlockRegistry::from_report(REPORT)
        .expect("test report")
        .with_block_entities(types, BTreeMap::default());
    let mut c = chunk();
    let chest = NbtCompound::new()
        .with("id", Nbt::String("minecraft:chest".to_owned()))
        .with(
            "LootTable",
            Nbt::String("minecraft:chests/simple_dungeon".to_owned()),
        )
        .with("LootTableSeed", Nbt::Long(7));
    let spawner = NbtCompound::new()
        .with("id", Nbt::String("minecraft:mob_spawner".to_owned()))
        .with("Delay", Nbt::Short(20));
    for (pos, data) in [((1, -5, 2), &chest), ((15, 70, 14), &spawner)] {
        let pos = BlockPos {
            x: pos.0,
            y: pos.1,
            z: pos.2,
        };
        let nbt = encode_to_vec(data);
        c.block_entities
            .make_mut()
            .insert(pos, BlockEntity { pos, nbt });
    }
    let packet = level_chunk(&c, Some(&reg)).expect("packet");
    let sent: Vec<_> = packet.chunk.block_entities.iter().collect();
    assert_eq!(sent.len(), 2);
    let chest = sent.iter().find(|e| e.y == -5).expect("the chest");
    assert_eq!((chest.packed_xz, chest.block_entity_type.0), (0x12, 1));
    assert_eq!(
        chest.data,
        OptionalNbt(None),
        "the loot stays on the server"
    );
    let spawner = sent.iter().find(|e| e.y == 70).expect("the spawner");
    assert_eq!((spawner.packed_xz, spawner.block_entity_type.0), (0xfe, 9));
    let delay = NbtCompound::new().with("Delay", Nbt::Short(20));
    assert_eq!(spawner.data, OptionalNbt(Some(Nbt::Compound(delay))));
}

#[test]
fn a_moving_block_is_sent_without_the_block_entity_it_carries() {
    let types = [("minecraft:piston".to_owned(), 11)].into();
    let reg = BlockRegistry::from_report(REPORT)
        .expect("test report")
        .with_block_entities(types, BTreeMap::default());
    let shown = NbtCompound::new()
        .with("blockState", Nbt::Compound(NbtCompound::new()))
        .with("facing", Nbt::Byte(5))
        .with("progress", Nbt::Float(0.5))
        .with("extending", Nbt::Byte(1))
        .with("source", Nbt::Byte(0));
    let carried = NbtCompound::new()
        .with("id", Nbt::String("minecraft:chest".to_owned()))
        .with("LootTableSeed", Nbt::Long(7));
    let mut saved = shown.clone().with("orewyn:carried", Nbt::Compound(carried));
    saved.insert("id", Nbt::String("minecraft:piston".to_owned()));
    let pos = BlockPos { x: 1, y: 2, z: 3 };
    let mut c = chunk();
    let nbt = encode_to_vec(&saved);
    c.block_entities
        .make_mut()
        .insert(pos, BlockEntity { pos, nbt });
    let packet = level_chunk(&c, Some(&reg)).expect("packet");
    let data: Vec<_> = packet
        .chunk
        .block_entities
        .iter()
        .map(|e| &e.data)
        .collect();
    assert_eq!(data, [&OptionalNbt(Some(Nbt::Compound(shown)))]);
}
