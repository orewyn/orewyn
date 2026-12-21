use loam_world::{
    BiomeRegistry, BlockEntity, BlockPos, BlockRegistry, HeightmapKind, SectionLight,
};

use super::*;

const REPORT: &str = r#"{
  "minecraft:air": {"states": [{"id": 0, "default": true}]},
  "minecraft:stone": {"states": [{"id": 1, "default": true}]},
  "minecraft:oak_log": {"properties": {"axis": ["x","y","z"]}, "states": [
    {"id": 2, "properties": {"axis": "x"}},
    {"id": 3, "default": true, "properties": {"axis": "y"}},
    {"id": 4, "properties": {"axis": "z"}}]}
}"#;

const VERSION: i32 = 5141;

fn codec() -> ChunkCodec {
    ChunkCodec {
        registries: Registries {
            blocks: BlockRegistry::from_report(REPORT).unwrap(),
            biomes: BiomeRegistry::new(
                ["minecraft:plains", "minecraft:desert", "minecraft:the_void"]
                    .map(String::from)
                    .to_vec(),
            ),
        },
        dimension: Dimension::OVERWORLD,
        data_version: VERSION,
    }
}

/// A chunk with stone, logs, three biomes, heightmaps, light and a block entity.
fn chunk(codec: &ChunkCodec) -> Chunk {
    let mut c = Chunk::empty(
        ChunkPos { x: -3, z: 7 },
        codec.dimension,
        codec.registries.formats(),
        0,
        0,
    );
    c.status = Status::Full;
    for x in 0..16 {
        for z in 0..16 {
            c.set_block(-48 + x, -64, 112 + z, 1);
            c.set_block(
                -48 + x,
                -63 + (x % 3),
                112 + z,
                2 + u32::try_from(z % 3).unwrap(),
            );
        }
    }
    c.set_biome(-48, 0, 112, 1);
    c.set_biome(-40, 100, 120, 2);
    let mut map = [0u16; 256];
    for (i, v) in map.iter_mut().enumerate() {
        *v = u16::try_from(i % 70).unwrap();
    }
    c.heightmaps.set_map(HeightmapKind::WorldSurface, map);
    for (i, s) in c.light.sky.iter_mut().enumerate() {
        *s = SectionLight::Uniform(if i > 5 { 15 } else { 0 });
    }
    c.light.block = vec![SectionLight::Uniform(0); c.light.sky.len()];
    let mut data = Box::new([0u8; 2048]);
    data[7] = 0x31;
    c.light.block[3] = SectionLight::Data(data);
    let pos = BlockPos {
        x: -47,
        y: -60,
        z: 113,
    };
    let chest = NbtCompound::new().with("id", Nbt::String("minecraft:chest".into()));
    c.block_entities.insert(
        pos,
        BlockEntity {
            pos,
            nbt: loam_protocol::encode_to_vec(&chest),
        },
    );
    c
}

fn contents(c: &Chunk) -> Vec<(Vec<u32>, Vec<u32>)> {
    c.sections
        .iter()
        .map(|s| {
            (
                (0..4096).map(|i| s.blocks.get(i)).collect(),
                (0..64).map(|i| s.biomes.get(i)).collect(),
            )
        })
        .collect()
}

#[test]
fn a_chunk_survives_nbt_and_back() {
    let codec = codec();
    let c = chunk(&codec);
    let nbt = codec.encode(&c).unwrap();
    let back = codec.decode(&nbt).unwrap();
    // The palette order may differ, so compare what the containers hold.
    assert_eq!(contents(&back), contents(&c));
    assert_eq!(back.heightmaps, c.heightmaps);
    assert_eq!(back.light, c.light);
    assert_eq!(back.block_entities, c.block_entities);
    assert_eq!(back.status, Status::Full);
    assert_eq!(back.block(-48, -64, 112), Some(1));
    assert_eq!(back.biome(-40, 100, 120), Some(2));
    // Writing what was read gives the same NBT.
    assert_eq!(codec.encode(&back).unwrap(), nbt);
}

#[test]
fn keys_the_model_does_not_hold_are_written_back() {
    let codec = codec();
    let mut nbt = codec.encode(&chunk(&codec)).unwrap();
    nbt.insert("InhabitedTime", Nbt::Long(99));
    nbt.insert("SomeFutureKey", Nbt::String("kept".into()));
    let loaded = codec.decode(&nbt).unwrap();
    assert!(!loaded.opaque.is_empty());
    let again = codec.encode(&loaded).unwrap();
    assert_eq!(again.get("InhabitedTime"), Some(&Nbt::Long(99)));
    assert_eq!(
        again.get("SomeFutureKey"),
        Some(&Nbt::String("kept".into()))
    );
}

#[test]
fn another_data_version_is_refused_with_the_chunk_and_0_1_4() {
    let codec = codec();
    let mut nbt = codec.encode(&chunk(&codec)).unwrap();
    nbt.insert("DataVersion", Nbt::Int(3_000));
    let err = codec.decode(&nbt).unwrap_err();
    assert!(matches!(
        err,
        AnvilError::DataVersion {
            x: -3,
            z: 7,
            found: 3_000,
            ..
        }
    ));
    let text = err.to_string();
    assert!(
        text.contains("3000") && text.contains("(-3, 7)") && text.contains("0.1.4"),
        "{text}"
    );
}

#[test]
fn an_unknown_block_or_biome_names_the_chunk() {
    let codec = codec();
    let nbt = codec.encode(&chunk(&codec)).unwrap();
    let mut other = codec;
    other.registries.biomes = BiomeRegistry::new(vec!["minecraft:plains".into()]);
    let err = other.decode(&nbt).unwrap_err().to_string();
    assert!(
        err.contains("chunk (-3, 7)") && err.contains("minecraft:desert"),
        "{err}"
    );
}

#[test]
fn an_unlit_chunk_stays_unlit() {
    let codec = codec();
    let mut c = chunk(&codec);
    c.light = ChunkLight::unlit(24);
    let nbt = codec.encode(&c).unwrap();
    assert_eq!(nbt.get("isLightOn"), Some(&Nbt::Byte(0)));
    assert_eq!(codec.decode(&nbt).unwrap().light, c.light);
}

#[test]
fn vanilla_statuses_without_a_step_map_to_the_nearest() {
    assert_eq!(
        status_from_name("minecraft:structure_starts"),
        Some(Status::Empty)
    );
    assert_eq!(
        status_from_name("minecraft:initialize_light"),
        Some(Status::Features)
    );
    assert_eq!(status_from_name("minecraft:spawn"), Some(Status::Light));
    assert_eq!(status_from_name("minecraft:full"), Some(Status::Full));
    assert_eq!(status_from_name("minecraft:nope"), None);
}

#[test]
fn a_chunk_upgraded_to_noise_biomes_gets_a_biome_for_each_block() {
    let codec = codec();
    let mut nbt = codec.encode(&chunk(&codec)).unwrap();
    let text = |s: &str| Nbt::String(s.to_owned());
    let list = |items| Nbt::List(loam_protocol::NbtList::new(items).unwrap());
    let retrogen = NbtCompound::new()
        .with("target_status", text("minecraft:full"))
        .with("statuses_to_rerun", list(vec![text("minecraft:biomes")]));
    nbt.insert("status", text("minecraft:noise_biomes"));
    nbt.insert("retrogen", Nbt::Compound(retrogen));
    let Some(Nbt::List(sections)) = nbt.get("sections") else {
        panic!("no sections");
    };
    let mut sections = sections.items().to_vec();
    for item in &mut sections {
        let Nbt::Compound(s) = item else { continue };
        if s.remove("biomes").is_some() {
            // The cell at x 4..8 is desert, the others plains.
            let mut words = vec![0i64; 1];
            words[0] = 2;
            let noise = NbtCompound::new()
                .with(
                    "palette",
                    list(vec![text("minecraft:plains"), text("minecraft:desert")]),
                )
                .with("data", Nbt::LongArray(words));
            s.insert("noise_biomes", Nbt::Compound(noise));
        }
    }
    nbt.insert("sections", list(sections));
    let read = codec.decode(&nbt).unwrap();
    assert_eq!(read.status, Status::Full);
    let section = &read.sections[0];
    assert_eq!(section.biomes.get((3 << 8) | (3 << 4) | 4), 1);
    assert_eq!(section.biomes.get(4 << 8 | 4), 0);
    assert!(codec.encode(&read).unwrap().get("retrogen").is_none());
}

#[test]
fn a_sky_layer_that_vanilla_leaves_out_takes_the_light_from_above() {
    use loam_world::SectionLight;
    let mut bottom = [0u8; 2048];
    bottom[..128].fill(0xff);
    let stored = [None, Some(SectionLight::Data(Box::new(bottom))), None];
    assert_eq!(
        light::fill_sky(&stored),
        vec![
            SectionLight::Uniform(15),
            SectionLight::Data(Box::new(bottom)),
            SectionLight::Uniform(15),
        ]
    );
}
