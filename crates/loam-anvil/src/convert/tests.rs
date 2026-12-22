use loam_world::{
    BiomeRegistry, BlockEntity, BlockPos, BlockRegistry, HeightmapKind, SectionLight, Status,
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
fn without_sky_light_no_sky_array_is_saved_and_the_chunk_loads_lit() {
    let mut codec = codec();
    codec.dimension = Dimension::NETHER;
    let pos = ChunkPos { x: 0, z: 0 };
    let formats = codec.registries.formats();
    let mut c = Chunk::empty(pos, codec.dimension, formats, 0, 0);
    c.status = Status::Full;
    let count = c.sections.len() + 2;
    c.light.block = vec![SectionLight::Uniform(3); count];
    // A sky layer with light, which such a dimension never saves or loads.
    c.light.sky = vec![SectionLight::Uniform(15); count];
    let nbt = codec.encode(&c).unwrap();
    assert_eq!(nbt.get("isLightOn"), Some(&Nbt::Byte(1)));
    let sections = nbt.get("sections").and_then(|s| match s {
        Nbt::List(l) => Some(l.items()),
        _ => None,
    });
    let has = |key| {
        let found = |s: &Nbt| s.as_compound().is_some_and(|s| s.get(key).is_some());
        sections.unwrap().iter().any(found)
    };
    assert!(has("BlockLight") && !has("SkyLight"));
    let back = codec.decode(&nbt).unwrap();
    assert!(back.light.is_lit());
    assert_eq!(back.light.sky, vec![SectionLight::Uniform(0); count]);
    assert_eq!(back.light.block, c.light.block);
}

#[test]
fn vanilla_statuses_without_a_step_map_to_the_nearest() {
    assert_eq!(
        status::from_name("minecraft:structure_starts"),
        Some(Status::Empty)
    );
    assert_eq!(
        status::from_name("minecraft:initialize_light"),
        Some(Status::Features)
    );
    assert_eq!(status::from_name("minecraft:spawn"), Some(Status::Light));
    assert_eq!(status::from_name("minecraft:full"), Some(Status::Full));
    assert_eq!(status::from_name("minecraft:nope"), None);
}

/// The chunk statuses of 26.4.1 (`reports/registries.json`). Vanilla refuses any other name.
const VANILLA_STATUSES: [&str; 11] = [
    "empty",
    "structure_starts",
    "structure_references",
    "noise_biomes",
    "biomes",
    "terrain",
    "features",
    "initialize_light",
    "light",
    "spawn",
    "full",
];

#[test]
fn every_status_is_written_and_read_with_a_vanilla_name() {
    let codec = codec();
    let mut c = chunk(&codec);
    for status in Status::ALL {
        c.status = status;
        let nbt = codec.encode(&c).unwrap();
        let name = nbt.get("status").and_then(Nbt::as_str).unwrap();
        let short = name.strip_prefix("minecraft:").unwrap();
        assert!(VANILLA_STATUSES.contains(&short), "{status:?} as {name}");
    }
    for name in VANILLA_STATUSES {
        let mut nbt = codec.encode(&c).unwrap();
        nbt.insert("status", Nbt::String(format!("minecraft:{name}")));
        assert!(codec.decode(&nbt).is_ok(), "{name}");
    }
}
