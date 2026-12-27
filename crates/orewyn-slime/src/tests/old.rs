//! Maps of versions 9 to 11, written by the tools of their time from a vanilla world of 1.18.2
//! (version 9, the default flat preset) and of 1.20.2 (versions 10 and 11, a void), changed
//! with `setblock` and `summon`.

use super::*;

const OLD_BLOCKS: &str = r#"{
  "minecraft:air": {"states": [{"id": 0, "default": true}]},
  "minecraft:stone": {"states": [{"id": 1, "default": true}]},
  "minecraft:gold_block": {"states": [{"id": 2, "default": true}]},
  "minecraft:copper_block": {"states": [{"id": 3, "default": true}]},
  "minecraft:chest": {
    "properties": {"facing": ["east"], "type": ["single"], "waterlogged": ["false"]},
    "states": [{"id": 4, "default": true,
      "properties": {"facing": "east", "type": "single", "waterlogged": "false"}}]},
  "minecraft:bedrock": {"states": [{"id": 6, "default": true}]},
  "minecraft:dirt": {"states": [{"id": 7, "default": true}]},
  "minecraft:grass_block": {
    "properties": {"snowy": ["false"]},
    "states": [{"id": 8, "default": true, "properties": {"snowy": "false"}}]},
  "minecraft:oak_stairs": {
    "properties": {"facing": ["east"], "half": ["top"], "shape": ["straight"],
      "waterlogged": ["false"]},
    "states": [{"id": 5, "default": true,
      "properties": {"facing": "east", "half": "top", "shape": "straight",
        "waterlogged": "false"}}]}
}"#;

fn old_slime() -> Slime {
    let mut format = slime();
    format.codec.registries.blocks = BlockRegistry::from_report(OLD_BLOCKS).unwrap();
    let biomes = ["minecraft:plains", "minecraft:the_void"];
    format.codec.registries.biomes = BiomeRegistry::new(biomes.map(str::to_owned).to_vec());
    format
}

/// The compounds of a list of the opaque part or of a block entity.
fn compounds<'a>(nbt: &'a NbtCompound, key: &str) -> Vec<&'a NbtCompound> {
    let Some(Nbt::List(list)) = nbt.get(key) else {
        panic!("no list {key}");
    };
    let compound = |item: &'a Nbt| match item {
        Nbt::Compound(c) => c,
        other => panic!("{other:?}"),
    };
    list.items().iter().map(compound).collect()
}

fn loads_what_the_tool_was_given(bytes: &[u8]) {
    let image = old_slime().decode(bytes, &overworld()).unwrap();
    let block = |x: i32, y: i32, z: i32| {
        let pos = ChunkPos {
            x: x >> 4,
            z: z >> 4,
        };
        image.chunks[&pos].block(x, y, z)
    };
    assert_eq!(block(1, 64, 1), Some(1));
    assert_eq!(block(1, -60, 1), Some(2));
    assert_eq!(block(-20, 70, -20), Some(3));
    assert_eq!(block(2, 64, 1), Some(4));
    assert_eq!(block(3, 64, 1), Some(5));
    assert_eq!(block(4, 64, 1), Some(0));

    let chunk = &image.chunks[&ChunkPos { x: 0, z: 0 }];
    assert_eq!(chunk.status, Status::Full);
    let chest = &chunk.block_entities[&BlockPos { x: 2, y: 64, z: 1 }];
    let chest = NbtCompound::decode(&mut chest.nbt.as_slice()).unwrap();
    let items = compounds(&chest, "Items");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].get("id"), Some(&text("minecraft:diamond")));
    // The upgrade renamed `Count`.
    assert_eq!(items[0].get("count"), Some(&Nbt::Int(5)));

    // The pig and the armour stand.
    assert_eq!(chunk.entities.as_ref().map(Vec::len), Some(1));
    assert_eq!(chunk.placed.as_ref().map(Vec::len), Some(1));
}

#[test]
fn a_version_9_map_of_1_18_loads() {
    loads_what_the_tool_was_given(include_bytes!("../../tests/fixtures/v9.slime"));
}

#[test]
fn a_version_10_map_loads() {
    loads_what_the_tool_was_given(include_bytes!("../../tests/fixtures/v10.slime"));
}

#[test]
fn a_version_11_map_loads() {
    loads_what_the_tool_was_given(include_bytes!("../../tests/fixtures/v11.slime"));
}

#[test]
fn a_cut_old_map_is_refused() {
    let format = old_slime();
    for bytes in [
        include_bytes!("../../tests/fixtures/v9.slime").as_slice(),
        include_bytes!("../../tests/fixtures/v11.slime").as_slice(),
    ] {
        for end in (3..bytes.len()).step_by(97) {
            assert!(format.decode(&bytes[..end], &overworld()).is_err(), "{end}");
        }
    }
}

/// Each packed part is within its limit, but together they are not.
#[test]
fn the_packed_parts_of_a_map_share_one_limit() {
    let mut input = cursor::Cursor::new(&include_bytes!("../../tests/fixtures/v11.slime")[7..]);
    let mut chunks = input.zstd("chunks").unwrap();
    // The first chunk's block entities claim more than all parts may have.
    let marker = [0x28, 0xb5, 0x2f, 0xfd];
    let frame = chunks.windows(4).position(|w| w == marker).unwrap();
    let claim = u32::try_from(MAX_PART + 1).unwrap();
    chunks[frame - 4..frame].copy_from_slice(&claim.to_be_bytes());
    let mut file = vec![0xb1, 0x0b, 11];
    file.extend(VERSION.to_be_bytes());
    for data in [chunks.as_slice(), &[]] {
        let packed = orewyn_storage::zstd::compress(data).unwrap();
        for size in [packed.len(), data.len()] {
            file.extend(u32::try_from(size).unwrap().to_be_bytes());
        }
        file.extend(packed);
    }
    let refused = old_slime().decode(&file, &overworld()).unwrap_err();
    assert!(refused.contains("outside 0 to"), "{refused}");
}
