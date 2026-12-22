use loam_world::{BlockRegistry, Chunk, ChunkPos, Dimension, Formats, Strategy};

use super::level_chunk;

/// Vanilla counts the fluid of a block state, and these plants always hold water.
#[test]
fn plants_that_always_hold_water_are_counted_as_fluid() {
    let report = r#"{
        "minecraft:air": {"states": [{"id": 0, "default": true}]},
        "minecraft:seagrass": {"states": [{"id": 1, "default": true}]},
        "minecraft:kelp": {"states": [{"id": 2, "default": true}]},
        "minecraft:bubble_column": {"states": [{"id": 3, "default": true}]},
        "minecraft:tall_seagrass": {"states": [{"id": 4, "default": true}]},
        "minecraft:kelp_plant": {"states": [{"id": 5, "default": true}]}
    }"#;
    let blocks = BlockRegistry::from_report(report).unwrap();
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 3 },
        biomes: Strategy::Biomes { global_bits: 1 },
    };
    let mut chunk = Chunk::empty(ChunkPos::default(), Dimension::OVERWORLD, formats, 0, 0);
    for (x, state) in (0..).zip(1..=5) {
        chunk.set_block(x, -64, 0, state);
    }

    let packet = level_chunk(&chunk, Some(&blocks)).unwrap();

    // The first chunk section starts with its block count and its fluid count.
    assert_eq!(packet.chunk.sections.as_ref()[..4], [0, 5, 0, 5]);
}
