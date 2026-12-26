//! Stored chunks past NBT: any compound decodes into the chunk model, the entities or the
//! points of interest, or is an error, never a panic.
#![no_main]

use std::sync::LazyLock;

use libfuzzer_sys::fuzz_target;
use orewyn::storage::anvil::entity::EntityChunk;
use orewyn::storage::anvil::poi::PoiChunk;
use orewyn::storage::anvil::{ChunkCodec, Registries};
use orewyn::wire::{Nbt, NbtCompound, NbtList};
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, Dimension};

const VERSION: i32 = 5141;

static CODEC: LazyLock<Option<ChunkCodec>> = LazyLock::new(|| {
    let report = r#"{
        "minecraft:air": {"states": [{"id": 0, "default": true}]},
        "minecraft:lever": {"properties": {"powered": ["true", "false"]}, "states": [
            {"id": 1, "properties": {"powered": "true"}},
            {"id": 2, "properties": {"powered": "false"}, "default": true}]}}"#;
    Some(ChunkCodec {
        registries: Registries {
            blocks: BlockRegistry::from_report(report).ok()?,
            biomes: BiomeRegistry::new(vec!["minecraft:plains".to_owned()]),
        },
        dimension: Dimension::OVERWORLD,
        data_version: VERSION,
    })
});

fuzz_target!(|data: &[u8]| {
    let mut input = data;
    let Ok(mut nbt) = NbtCompound::decode_stored(&mut input) else {
        return;
    };
    let _ = EntityChunk::decode(&nbt, "fuzz");
    let _ = PoiChunk::decode(&nbt, "fuzz");
    let Some(codec) = CODEC.as_ref() else {
        return;
    };
    // Without these keys nearly every input fails before the sections.
    nbt.insert("DataVersion", Nbt::Int(VERSION));
    for (key, value) in [("xPos", 0), ("yPos", -4), ("zPos", 0)] {
        if nbt.get(key).is_none() {
            nbt.insert(key, Nbt::Int(value));
        }
    }
    if nbt.get("status").is_none() {
        nbt.insert("status", Nbt::String("minecraft:full".to_owned()));
    }
    if nbt.get("sections").is_none() {
        nbt.insert("sections", Nbt::List(NbtList::default()));
    }
    if let Ok(chunk) = codec.decode(&nbt) {
        let _ = codec.encode(&chunk);
    }
});
