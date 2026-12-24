//! POI chunks as NBT and in region files.

use crate::protocol::NbtList;

use super::*;

fn record(pos: [i32; 3], kind: &str, free: Option<i32>) -> Nbt {
    let mut out = NbtCompound::new()
        .with("pos", Nbt::IntArray(pos.to_vec()))
        .with("type", Nbt::String(kind.into()));
    if let Some(free) = free {
        out.insert("free_tickets", Nbt::Int(free));
    }
    Nbt::Compound(out)
}

/// What vanilla writes: defaults (`free_tickets` 0, `Valid` false) are left out.
fn vanilla() -> NbtCompound {
    let records = vec![
        record([14, -60, 21], "minecraft:meeting", Some(31)),
        record([2, -60, 24], "minecraft:home", None),
    ];
    let section = NbtCompound::new()
        .with("Records", Nbt::List(NbtList::new(records).unwrap()))
        .with("Valid", Nbt::Byte(1));
    let empty = NbtCompound::new().with("Records", Nbt::List(NbtList::default()));
    let sections = NbtCompound::new()
        .with("-4", Nbt::Compound(section))
        .with("3", Nbt::Compound(empty));
    NbtCompound::new()
        .with("Sections", Nbt::Compound(sections))
        .with("DataVersion", Nbt::Int(5141))
}

#[test]
fn a_vanilla_chunk_round_trips() {
    let chunk = PoiChunk::decode(&vanilla(), "t").unwrap();
    assert!(chunk.sections[&-4].valid);
    assert!(!chunk.sections[&3].valid);
    let free: Vec<_> = chunk.sections[&-4]
        .records()
        .map(|r| r.free_tickets)
        .collect();
    // Sorted by position in the section.
    assert_eq!(free, [0, 31]);
    let again = chunk.encode();
    assert_eq!(PoiChunk::decode(&again, "t").unwrap(), chunk);
    let sections = again.get("Sections").unwrap().as_compound().unwrap();
    let section = sections.get("-4").unwrap().as_compound().unwrap();
    assert_eq!(section.get("Valid"), Some(&Nbt::Byte(1)));
    let records = match section.get("Records") {
        Some(Nbt::List(records)) => Some(records),
        _ => None,
    };
    let records = records.unwrap();
    let home = records.items()[0].as_compound().unwrap();
    assert_eq!(home.get("free_tickets"), None);
}

fn one(key: &str, v: Nbt) -> NbtCompound {
    NbtCompound::new().with(key, v)
}

#[test]
fn anything_vanilla_does_not_write_is_an_error() {
    let bad = |nbt: NbtCompound| PoiChunk::decode(&nbt, "t").is_err();
    assert!(bad(vanilla().with("Other", Nbt::Int(1))));
    let sections =
        |key: &str, v: Nbt| NbtCompound::new().with("Sections", Nbt::Compound(one(key, v)));
    assert!(bad(sections("x", Nbt::Compound(NbtCompound::new()))));
    assert!(bad(sections("0", Nbt::Int(0))));
    let records = NbtList::new(vec![Nbt::Compound(NbtCompound::new())]).unwrap();
    assert!(bad(sections(
        "0",
        Nbt::Compound(one("Records", Nbt::List(records)))
    )));
}

#[test]
fn the_index_saves_and_loads_through_region_files() {
    let dir = tempfile::tempdir().unwrap();
    let world = WorldFolder::new(dir.path());
    let mut files = world.poi("minecraft:overworld", true).unwrap();
    let mut index = index(&[(at(-1, 70, -1), "meeting")]);
    assert!(index.claim(at(-1, 70, -1)));
    for (x, z) in index.take_dirty() {
        index
            .chunk(x, z)
            .unwrap()
            .save(&mut files, x, z, 0)
            .unwrap();
    }
    assert!(
        dir.path()
            .join("dimensions/minecraft/overworld/poi/r.-1.-1.mca")
            .exists()
    );
    let mut loaded = PoiIndex::new(5141);
    let chunk = PoiChunk::load(&mut files, -1, -1, 5141).unwrap().unwrap();
    loaded.load_chunk(-1, -1, chunk);
    assert_eq!(loaded.get(at(-1, 70, -1)).unwrap().free_tickets, 31);
    assert!(PoiChunk::load(&mut files, -1, -1, 1).is_err());
}
