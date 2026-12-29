#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::wire::{Decode as _, Nbt, NbtCompound, encode_to_vec, write_str, write_varint};
use orewyn_shared::world::{
    BlockEntity, BlockPos, ChunkPos, Dimension, Formats, SectionLight, Status, Strategy,
};

use super::*;

/// 300 states: air, stone, `log[axis]`, two grasses and 294 fillers, to reach direct palettes.
fn blocks() -> BlockRegistry {
    let one = |id: u32| format!(r#"{{"states":[{{"id":{id},"default":true}}]}}"#);
    let mut report = vec![
        format!(r#""minecraft:air":{}"#, one(0)),
        format!(r#""minecraft:stone":{}"#, one(1)),
        r#""minecraft:log":{"states":[{"id":2,"properties":{"axis":"x"}},
            {"id":3,"default":true,"properties":{"axis":"y"}}]}"#
            .to_owned(),
        format!(r#""minecraft:short_grass":{}"#, one(4)),
        format!(r#""minecraft:dirt":{}"#, one(5)),
    ];
    report.extend((6..300).map(|i| format!(r#""minecraft:b{i}":{}"#, one(i))));
    BlockRegistry::from_report(&format!("{{{}}}", report.join(","))).unwrap()
}

/// Upgrades by renaming `stone` to `dirt`.
struct Rename;

impl WorldUpgrader for Rename {
    fn upgrade(&self, _: &str, _: i32, nbt: &[u8]) -> Result<Vec<u8>, String> {
        fn walk(n: &Nbt) -> Nbt {
            match n {
                Nbt::String(s) if s == "minecraft:stone" => Nbt::String("minecraft:dirt".into()),
                Nbt::List(l) => {
                    Nbt::List(wire::NbtList::new(l.items().iter().map(walk).collect()).unwrap())
                }
                Nbt::Compound(c) => {
                    let mut out = NbtCompound::new();
                    c.iter().for_each(|(k, v)| out.insert(k, walk(v)));
                    Nbt::Compound(out)
                }
                other => other.clone(),
            }
        }
        let c = NbtCompound::decode(&mut &*nbt).map_err(|e| e.to_string())?;
        Ok(encode_to_vec(&walk(&Nbt::Compound(c))))
    }
}

fn polar() -> Polar {
    polar_at(5000)
}

pub(super) fn polar_at(data_version: i32) -> Polar {
    let biomes = BiomeRegistry::new(vec!["minecraft:plains".into(), "minecraft:desert".into()]);
    Polar::new(blocks(), biomes, data_version, Arc::new(Rename))
}

pub(super) fn overworld() -> DimensionType {
    DimensionType {
        id: DimensionType::OVERWORLD.into(),
        extent: Dimension::OVERWORLD,
        logical_height: 384,
        has_ceiling: false,
        ambient_light: 0.0,
    }
}

fn sample() -> WorldImage {
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 9 },
        biomes: Strategy::Biomes { global_bits: 1 },
    };
    let pos = ChunkPos { x: -3, z: 70 };
    let mut chunk = Chunk::empty(pos, Dimension::OVERWORLD, formats, 0, 0);
    // A linear palette, a hash palette of 20 and a global container of 300.
    chunk.set_block(-48, -64, 1120, 2);
    for i in 0..20 {
        chunk.set_block(-48 + i % 16, -48 + i / 16, 1120, u32::try_from(i).unwrap());
    }
    for i in 0..300 {
        chunk.set_block(-48 + i % 16, -32, 1120 + i / 16, u32::try_from(i).unwrap());
    }
    chunk.set_biome(-48, 0, 1120, 1);
    chunk
        .heightmaps
        .set_map(HeightmapKind::WorldSurface, [7; 256]);
    chunk.status = Status::Full;
    chunk.light.sky.fill(SectionLight::Uniform(15));
    chunk.light.sky[0] = SectionLight::Uniform(0);
    chunk.light.block.fill(SectionLight::Uniform(0));
    chunk.light.block[3].set(1, 2, 3, 9);
    let at = BlockPos {
        x: -47,
        y: -5,
        z: 1135,
    };
    let nbt = encode_to_vec(&NbtCompound::new().with("id", Nbt::String("minecraft:sign".into())));
    chunk
        .block_entities
        .insert(at, BlockEntity { pos: at, nbt });
    let user = NbtCompound::new().with(USER_DATA, Nbt::ByteArray(vec![1, -2]));
    chunk.opaque = encode_to_vec(&user);
    let mut image = WorldImage {
        user: vec![4, 5, 6],
        ..WorldImage::default()
    };
    image.chunks.insert(pos, chunk.into());
    image
}

#[test]
fn a_world_comes_back_as_it_was_written() {
    let (polar, image) = (polar(), sample());
    let bytes = polar.encode(&image, &overworld()).unwrap();
    let back = polar.decode(&bytes, &overworld()).unwrap();
    assert_eq!(back.user, image.user);
    let pos = ChunkPos { x: -3, z: 70 };
    let (a, b) = (&image.chunks[&pos], &back.chunks[&pos]);
    for (i, (s, t)) in a.sections.iter().zip(&b.sections).enumerate() {
        for at in 0..4096 {
            assert_eq!(s.blocks.get(at), t.blocks.get(at), "section {i}, {at}");
            assert_eq!(s.biomes.get(at), t.biomes.get(at), "section {i}, {at}");
        }
    }
    assert_eq!(a.light, b.light);
    assert_eq!(a.heightmaps, b.heightmaps);
    assert_eq!(a.block_entities, b.block_entities);
    assert_eq!(a.opaque, b.opaque);
    assert_eq!(b.status, Status::Full);
    assert!(polar.losses(a).is_empty());
}

#[test]
fn what_polar_cannot_hold_is_reported_and_partial_chunks_are_left_out() {
    let (polar, mut image) = (polar(), sample());
    let chunk = Arc::make_mut(image.chunks.values_mut().next().unwrap());
    chunk.ticks.blocks = vec![orewyn_shared::world::ticks::SavedTick {
        pos: BlockPos { x: 0, y: 0, z: 0 },
        name: "minecraft:sand".to_owned(),
        delay: 2,
        priority: orewyn_shared::world::ticks::TickPriority::Normal,
    }];
    chunk.boats = Some(Vec::new());
    assert_eq!(polar.losses(chunk), ["scheduled ticks"]);
    chunk.placed = Some(vec![orewyn_shared::world::SavedPlaced {
        uuid: [1; 16],
        values: Vec::new(),
        position: [0.0; 3].into(),
        rotation: [0.0; 2].into(),
        body: orewyn_shared::world::PlacedBody::Stand(Box::default()),
        nbt: Vec::new(),
    }]);
    assert_eq!(polar.losses(chunk), ["scheduled ticks", "entities"]);
    chunk.status = Status::Features;
    assert_eq!(polar.losses(chunk), ["partly generated chunks"]);
    let bytes = polar.encode(&image, &overworld()).unwrap();
    assert!(
        polar
            .decode(&bytes, &overworld())
            .unwrap()
            .chunks
            .is_empty()
    );
}

/// A file of an old version with one chunk: one section with `stone` and `grass`, the rest
/// empty, biomes by cell, uncompressed.
fn old(version: i16, data_version: i32, second: &str) -> Vec<u8> {
    let mut chunk = vec![0, 0];
    chunk.push(0);
    write_varint(&mut chunk, 2);
    write_str(&mut chunk, "minecraft:stone");
    write_str(&mut chunk, second);
    write_varint(&mut chunk, 64);
    // One bit for each entry: the first is grass, the others stone.
    chunk.extend(1u64.to_be_bytes());
    chunk.extend([0; 63 * 8]);
    write_varint(&mut chunk, 1);
    write_str(&mut chunk, "minecraft:desert");
    if version > 1 {
        chunk.extend([0, 0]); // no block light, no sky light
    } else {
        chunk.push(0);
    }
    chunk.extend([1; 23]);
    write_varint(&mut chunk, 0); // block entities
    chunk.extend([0; 4]); // heightmaps
    if version > 2 {
        write_varint(&mut chunk, 0);
    }
    let mut content = vec![(-4i8).cast_unsigned(), 19];
    if version > 4 {
        write_varint(&mut content, 0);
    }
    write_varint(&mut content, 1);
    content.extend(chunk);
    let mut file = b"Polr".to_vec();
    file.extend(version.to_be_bytes());
    if version >= 6 {
        write_varint(&mut file, data_version);
    }
    file.push(0);
    write_varint(&mut file, i32::try_from(content.len()).unwrap());
    file.extend(content);
    file
}

fn first_two(file: &[u8]) -> (u32, u32) {
    let image = polar().decode(file, &overworld()).unwrap();
    let chunk = &image.chunks[&ChunkPos { x: 0, z: 0 }];
    assert_eq!(chunk.biome(3, -64, 3), Some(1));
    (
        chunk.block(0, -64, 0).unwrap(),
        chunk.block(1, -64, 0).unwrap(),
    )
}

#[test]
fn old_versions_are_read() {
    // Versions 1 to 5 have no data version and call short grass `grass`.
    for version in 1..=5 {
        let found = first_two(&old(version, 0, "grass"));
        assert_eq!(found, (4, 1), "version {version}");
    }
    assert_eq!(first_two(&old(7, 5000, "short_grass")), (4, 1));
}

#[test]
fn data_of_an_older_data_version_goes_through_the_upgrader() {
    // The test upgrader renames stone to dirt.
    assert_eq!(first_two(&old(8, 4000, "short_grass")), (4, 5));
}

#[test]
fn newer_broken_and_pre_1_18_files_are_refused() {
    let polar = polar();
    let refused = |file: &[u8]| polar.decode(file, &overworld()).unwrap_err();
    assert!(refused(&old(9, 5000, "stone")).contains("Polar version 9"));
    assert!(refused(&old(8, 5001, "stone")).contains("newer"));
    assert!(refused(&old(8, 2000, "stone")).contains("before 1.18"));
    assert!(refused(&old(8, 5000, "grass")).contains("unknown block state"));
    assert!(refused(b"Anvil").contains("not a Polar file"));
    let whole = old(8, 5000, "stone");
    for len in 0..whole.len() {
        assert!(polar.decode(&whole[..len], &overworld()).is_err(), "{len}");
    }
}
