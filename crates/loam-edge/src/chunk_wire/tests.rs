//! What the chunk packet carries, as the vanilla server 26.4.1 sends it.

#![expect(clippy::indexing_slicing, reason = "a test")]

use loam_world::{
    BlockRegistry, Chunk, ChunkPos, Dimension, Formats, HeightmapKind, SectionLight, Strategy,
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
    c.light.sky = vec![SectionLight::Uniform(15); layers];
    c.light.block = vec![SectionLight::Uniform(0); layers];
    c.light.sky[0] = SectionLight::Uniform(0);
    c.light.sky[1] = SectionLight::Data(Box::new([0x5F; 2048]));
    // Fully lit, but below a layer that is not: a client would read it from that layer.
    c.light.sky[2] = SectionLight::Uniform(15);
    c.light.sky[3] = SectionLight::Data(Box::new([0xFF; 2048]));
    let (mask, sent) = sky_sent(&c);
    let mut want = vec![false; layers];
    want[1..4].fill(true);
    assert_eq!(mask, want);
    assert_eq!(sent, 3);

    c.light.sky = vec![SectionLight::Uniform(15); layers];
    assert_eq!(sky_sent(&c), (vec![false; layers], 0), "a chunk of air");
}
