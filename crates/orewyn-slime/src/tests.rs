use orewyn_anvil::{ENTITIES_KEY, POI_KEY, Registries};
use orewyn_model::clock::{Clock as _, SystemClock};
use orewyn_model::wire::{Decode as _, Nbt, NbtCompound, NbtList, encode_to_vec};
use orewyn_shared::world::ticks::{SavedTick, TickPriority};
use orewyn_shared::world::{
    BiomeRegistry, BlockEntity, BlockPos, BlockRegistry, ChunkPos, Dimension, SectionLight, Status,
};
use orewyn_storage::upgrade::VanillaUpgrade;

use super::*;

mod files;
mod old;

const REPORT: &str = r#"{
  "minecraft:air": {"states": [{"id": 0, "default": true}]},
  "minecraft:stone": {"states": [{"id": 1, "default": true}]}
}"#;
const VERSION: i32 = 5141;

fn slime() -> Slime {
    let codec = ChunkCodec {
        registries: Registries {
            blocks: BlockRegistry::from_report(REPORT).unwrap(),
            biomes: BiomeRegistry::new(["minecraft:plains".to_owned()].to_vec()),
        },
        dimension: Dimension::OVERWORLD,
        data_version: VERSION,
    };
    Slime::new(codec, Arc::new(VanillaUpgrade::new(VERSION)))
}

fn overworld() -> DimensionType {
    DimensionType {
        id: DimensionType::OVERWORLD.to_owned(),
        extent: Dimension::OVERWORLD,
        logical_height: 384,
        has_ceiling: false,
        ambient_light: 0.0,
    }
}

fn text(v: &str) -> Nbt {
    Nbt::String(v.to_owned())
}

fn one(v: NbtCompound) -> Nbt {
    Nbt::List(NbtList::new(vec![Nbt::Compound(v)]).unwrap())
}

/// A compressed part as a file holds it: both sizes and the zstd data.
fn put_part(file: &mut Vec<u8>, data: &[u8]) {
    let packed = orewyn_storage::zstd::compress(data).unwrap();
    for size in [packed.len(), data.len()] {
        file.extend(u32::try_from(size).unwrap().to_be_bytes());
    }
    file.extend(packed);
}

/// A chunk with something in every part of the format.
fn full_chunk(x: i32) -> Chunk {
    let codec = slime().codec;
    let mut c = Chunk::empty(
        ChunkPos { x, z: 2 },
        codec.dimension,
        codec.registries.formats(),
        0,
        0,
    );
    c.status = Status::Full;
    c.set_block(x * 16 + 1, -64, 33, 1);
    let sky = c.light.sky.len();
    // The layer below the build height has no place in the file. It holds no blocks, so it
    // is read as the bottom of the layer above, as vanilla reads it.
    c.light.make_mut().sky = vec![SectionLight::Uniform(15); sky];
    c.light.make_mut().block = vec![SectionLight::Uniform(0); sky];
    let mut data = Box::new([0u8; 2048]);
    data[9] = 0x5a;
    c.light.make_mut().block[4] = SectionLight::Data(data.into());
    let pos = BlockPos {
        x: x * 16,
        y: 3,
        z: 32,
    };
    let nbt = encode_to_vec(&NbtCompound::new().with("id", text("minecraft:chest")));
    c.block_entities
        .make_mut()
        .insert(pos, BlockEntity { pos, nbt });
    let tick = |name: &str| SavedTick {
        pos,
        name: name.to_owned(),
        delay: 3,
        priority: TickPriority::High,
    };
    c.ticks.make_mut().blocks = vec![tick("minecraft:sand")];
    c.ticks.make_mut().fluids = vec![tick("minecraft:water")];
    let named = |v| NbtCompound::new().with("id", text(v));
    let opaque = NbtCompound::new()
        .with(ENTITIES_KEY, one(named("minecraft:pig")))
        .with(POI_KEY, Nbt::Compound(named("poi")))
        .with("InhabitedTime", Nbt::Long(77))
        .with(chunk::CUSTOM, Nbt::Compound(named("plugin data")))
        .with(
            chunk::PARTS,
            Nbt::Compound(NbtCompound::new().with("8", Nbt::ByteArray(vec![1, 2, 3]))),
        );
    c.opaque = encode_to_vec(&opaque).into();
    c
}

/// The opaque part by key, since the order of the keys is not kept.
fn opaque(c: &Chunk) -> std::collections::BTreeMap<String, Nbt> {
    let parsed = NbtCompound::decode(&mut c.opaque.as_slice()).unwrap();
    parsed
        .into_entries()
        // A fresh chunk's defaults are not kept.
        .filter(|(k, _)| !["LastUpdate", "structures"].contains(&k.as_str()))
        .collect()
}

fn image() -> WorldImage {
    let mut image = WorldImage::default();
    for x in [-1, 5] {
        let c = full_chunk(x);
        image.chunks.insert(c.pos, c.into());
    }
    NbtCompound::new()
        .with("map", text("arena"))
        .encode_named("", &mut image.user);
    image
}

#[test]
fn everything_survives_a_save_and_load() {
    let format = slime();
    let before = image();
    let bytes = format.encode(&before, &overworld()).unwrap();
    assert_eq!(bytes[..8], [0xb1, 0x0b, 13, 0, 0, 0x14, 0x15, 15]);
    let after = format.decode(&bytes, &overworld()).unwrap();
    assert_eq!(after.user, before.user);
    assert_eq!(after.chunks.len(), 2);
    for (pos, was) in &before.chunks {
        let is = &after.chunks[pos];
        assert_eq!(opaque(is), opaque(was));
        assert_eq!(is.sections, was.sections);
        assert_eq!(is.light, was.light);
        assert_eq!(is.block_entities, was.block_entities);
        assert_eq!(is.status, was.status);
    }
    let again = format.encode(&after, &overworld()).unwrap();
    assert_eq!(format.decode(&again, &overworld()).unwrap(), after);
}

#[test]
fn an_unfinished_chunk_keeps_its_status() {
    let format = slime();
    let mut before = image();
    for c in before.chunks.values_mut() {
        Arc::make_mut(c).status = Status::Features;
    }
    let bytes = format.encode(&before, &overworld()).unwrap();
    let after = format.decode(&bytes, &overworld()).unwrap();
    assert!(after.chunks.values().all(|c| c.status == Status::Features));
}

#[test]
fn entities_and_poi_go_through_the_anvil_files() {
    use orewyn_model::model::world_storage::WorldStorage as _;
    let dir = tempfile::tempdir().unwrap();
    let anvil = orewyn_anvil::AnvilStorage::new(slime().codec);
    let path = dir.path().join("world").display().to_string();
    let chunk = full_chunk(1);
    anvil.open("a:b", &path, &overworld()).unwrap();
    anvil.save("a:b", std::slice::from_ref(&chunk)).unwrap();
    let region = dir.path().join("world/dimensions/minecraft/overworld");
    assert!(region.join("entities/r.0.0.mca").exists());
    assert!(region.join("poi/r.0.0.mca").exists());
    let back = anvil.load("a:b", &[chunk.pos]).unwrap().remove(0).unwrap();
    assert_eq!(opaque(&back), opaque(&chunk));
}

#[test]
#[ignore = "a measurement, not a check: run with --release --nocapture"]
fn measure() {
    let format = slime();
    let mut image = WorldImage::default();
    for x in 0..32 {
        for z in 0..32 {
            let mut c = full_chunk(x);
            c.pos.z = z;
            c.block_entities.make_mut().clear();
            for i in 0..4096 {
                let y = -64 + (i >> 8) * 16;
                c.set_block(x * 16 + (i & 15), y + (i % 7), z * 16 + ((i >> 4) & 15), 1);
            }
            image.chunks.insert(c.pos, c.into());
        }
    }
    let start = SystemClock.now();
    let bytes = format.encode(&image, &overworld()).unwrap();
    let written = SystemClock.now().duration_since(start);
    let start = SystemClock.now();
    format.decode(&bytes, &overworld()).unwrap();
    println!(
        "{} chunks, {} bytes, write {written:?}, read {:?}",
        image.chunks.len(),
        bytes.len(),
        SystemClock.now().duration_since(start)
    );
}
