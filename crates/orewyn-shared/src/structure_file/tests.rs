use alloc::string::ToString;
use alloc::vec;

use super::*;

fn compound(entries: Vec<(&str, Tag)>) -> Tag {
    Tag::Compound(
        entries
            .into_iter()
            .map(|(n, t)| (n.to_string(), t))
            .collect(),
    )
}

fn string(s: &str) -> Tag {
    Tag::String(s.to_string())
}

fn ints(v: [i32; 3]) -> Tag {
    Tag::List(v.map(Tag::Int).into())
}

fn block_tag(pos: [i32; 3], state: i32, entity: Option<Tag>) -> Tag {
    let mut entries = vec![("pos", ints(pos)), ("state", Tag::Int(state))];
    entries.extend(entity.map(|e| ("nbt", e)));
    compound(entries)
}

/// A structure of size 2 by 1 by 1 with these blocks, its palette under `key`.
fn file(key: &str, blocks: Vec<Tag>) -> Vec<u8> {
    let properties = compound(vec![("facing", string("east")), ("type", string("single"))]);
    let palette = Tag::List(vec![
        compound(vec![("Name", string("minecraft:stone"))]),
        compound(vec![
            ("Name", string("minecraft:chest")),
            ("Properties", properties),
        ]),
    ]);
    let palette = if key == "palettes" {
        Tag::List(vec![palette])
    } else {
        palette
    };
    let root = compound(vec![
        ("DataVersion", Tag::Int(4000)),
        ("size", ints([2, 1, 1])),
        (key, palette),
        ("blocks", Tag::List(blocks)),
    ]);
    let mut out = Vec::new();
    nbt::write(&root, &mut out);
    out
}

#[test]
fn a_structure_gives_its_blocks_and_block_entities() {
    let chest = compound(vec![("id", string("minecraft:chest"))]);
    for key in ["palette", "palettes"] {
        let bytes = file(key, vec![block_tag([1, 0, 0], 1, Some(chest.clone()))]);
        let got = Structure::read(&gzip::deflate(&bytes)).unwrap();
        assert_eq!((got.size, got.data_version), (BlockPos::new(2, 1, 1), 4000));
        assert_eq!(
            got.palette,
            [
                "minecraft:stone",
                "minecraft:chest[facing=east,type=single]"
            ]
        );
        // The position that the file leaves out is not listed.
        assert_eq!(got.blocks.len(), 1);
        let block = &got.blocks[0];
        assert_eq!((block.pos, block.state), (BlockPos::new(1, 0, 0), 1));
        let entity = nbt::read_unnamed(block.entity.as_deref().unwrap()).unwrap();
        assert_eq!(entity, chest);
    }
}

#[test]
fn a_bad_structure_fails() {
    let outside = file("palette", vec![block_tag([2, 0, 0], 0, None)]);
    assert_eq!(
        Structure::from_nbt(&outside),
        Err(Error::BadData("a block outside the size"))
    );
    let unknown = file("palette", vec![block_tag([0, 0, 0], 2, None)]);
    assert_eq!(
        Structure::from_nbt(&unknown),
        Err(Error::BadData("a block state outside the palette"))
    );
    assert_eq!(
        Structure::from_nbt(&file("other", Vec::new())),
        Err(Error::Missing("palette"))
    );
    assert!(matches!(Structure::read(b"no gzip"), Err(Error::Format(_))));
}

/// Saved by a structure block of vanilla 26.4.1: stone, a chest with items, a position left
/// out by a structure void, and stairs and air above.
#[test]
fn a_file_that_vanilla_saved_is_read() {
    let got = Structure::read(include_bytes!("chest_corner.nbt")).unwrap();
    assert_eq!(got.size, BlockPos::new(3, 2, 1));
    assert_eq!(got.blocks.len(), 5);
    let state = |pos| {
        let block = got.blocks.iter().find(|b| b.pos == BlockPos::from(pos))?;
        Some(got.palette[block.state].as_str())
    };
    assert_eq!(state([0, 0, 0]), Some("minecraft:stone"));
    assert_eq!(state([2, 0, 0]), None);
    let stairs = state([0, 1, 0]).unwrap();
    assert!(stairs.starts_with("minecraft:oak_stairs[") && stairs.contains("facing=west"));
    assert!(got.blocks.iter().any(|b| b.entity.is_some()));
}

proptest::proptest! {
    #[test]
    fn any_bytes_are_a_structure_or_an_error(
        bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..512),
        at in proptest::prelude::any::<proptest::sample::Index>(),
        byte in proptest::prelude::any::<u8>(),
    ) {
        let _ = Structure::read(&bytes);
        let _ = Structure::from_nbt(&bytes);
        let mut damaged = file("palette", vec![block_tag([1, 0, 0], 0, None)]);
        let at = at.index(damaged.len());
        damaged[at] = byte;
        let _ = Structure::from_nbt(&damaged);
    }
}
