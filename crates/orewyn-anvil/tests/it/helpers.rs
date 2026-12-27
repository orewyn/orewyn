//! The chunks and worlds that tests of the Anvil storage start from, also those of `orewyn`.

use orewyn_anvil::{ChunkCodec, Registries};
use orewyn_model::wire::{Nbt, NbtCompound};
use orewyn_shared::world::{
    BiomeRegistry, BlockRegistry, Chunk, ChunkPos, Dimension, DimensionType, Status,
};

const REPORT: &str = r#"{
  "minecraft:air": {"states": [{"id": 0, "default": true}]},
  "minecraft:stone": {"states": [{"id": 1, "default": true}]}
}"#;
pub(crate) const VERSION: i32 = 5141;

pub(crate) fn codec(data_version: i32) -> ChunkCodec {
    ChunkCodec {
        registries: Registries {
            blocks: BlockRegistry::from_report(REPORT).unwrap(),
            biomes: BiomeRegistry::new(vec!["minecraft:plains".into()]),
        },
        dimension: Dimension::OVERWORLD,
        data_version,
    }
}

pub(crate) fn stone_chunk(codec: &ChunkCodec, x: i32, z: i32) -> Chunk {
    let mut c = Chunk::empty(
        ChunkPos { x, z },
        Dimension::OVERWORLD,
        codec.registries.formats(),
        0,
        0,
    );
    c.status = Status::Full;
    c.set_block(x * 16, -64, z * 16, 1);
    c
}

pub(crate) fn overworld() -> DimensionType {
    DimensionType {
        id: DimensionType::OVERWORLD.to_owned(),
        extent: Dimension::OVERWORLD,
        logical_height: 384,
        has_ceiling: false,
        ambient_light: 0.0,
    }
}

/// `chunk` as an upgrade leaves a chunk of an older version, with its `blending_data`.
pub(crate) fn upgraded(codec: &ChunkCodec, chunk: &Chunk) -> Chunk {
    with_sections(codec, chunk, -4, 20)
}

pub(crate) fn with_sections(codec: &ChunkCodec, chunk: &Chunk, min: i32, max: i32) -> Chunk {
    let mut nbt = codec.encode(chunk).unwrap();
    let data = NbtCompound::new()
        .with("min_section", Nbt::Int(min))
        .with("max_section", Nbt::Int(max));
    nbt.insert("blending_data", Nbt::Compound(data));
    codec.decode(&nbt).unwrap()
}
