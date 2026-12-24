//! Entity chunks in region files.

use crate::protocol::{Nbt, NbtCompound};

use super::super::{Entity, EntityChunk};
use super::shapes;
use crate::storage::anvil::world::WorldFolder;
use crate::storage::anvil::{AnvilError, Regions};

const OVERWORLD: &str = "minecraft:overworld";

fn regions(dir: &std::path::Path) -> Regions {
    WorldFolder::new(dir).entities(OVERWORLD, true).unwrap()
}

fn chunk() -> EntityChunk {
    EntityChunk {
        data_version: Some(5141),
        entities: shapes::all()
            .iter()
            .map(|(nbt, _)| Entity::decode(nbt))
            .collect(),
        extra: NbtCompound::new(),
    }
}

#[test]
fn chunks_round_trip_in_the_entities_folder() {
    let dir = tempfile::tempdir().unwrap();
    let written = chunk();
    written.save(&mut regions(dir.path()), -1, 33, 7).unwrap();
    let path = dir
        .path()
        .join("dimensions/minecraft/overworld/entities/r.-1.1.mca");
    assert!(path.exists(), "vanilla's folder");
    let mut again = regions(dir.path());
    let read = EntityChunk::load(&mut again, -1, 33, 5141).unwrap();
    assert_eq!(read, Some(written));
    let nbt = again.read_nbt(-1, 33).unwrap().unwrap();
    assert_eq!(nbt.get("Position"), Some(&Nbt::IntArray(vec![-1, 33])));
    assert_eq!(EntityChunk::load(&mut again, 0, 0, 5141).unwrap(), None);
}

#[test]
fn a_chunk_without_entities_is_removed() {
    let dir = tempfile::tempdir().unwrap();
    let mut files = regions(dir.path());
    chunk().save(&mut files, 2, 3, 0).unwrap();
    EntityChunk::default().save(&mut files, 2, 3, 0).unwrap();
    assert_eq!(files.chunks().unwrap(), Vec::new());
    // Removing what was never stored creates nothing.
    EntityChunk::default().save(&mut files, 99, 99, 0).unwrap();
    assert_eq!(files.chunks().unwrap(), Vec::new());
}

#[test]
fn another_data_version_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut files = regions(dir.path());
    chunk().save(&mut files, 0, 0, 0).unwrap();
    let error = EntityChunk::load(&mut files, 0, 0, 9999).unwrap_err();
    assert!(matches!(error, AnvilError::DataVersion { found: 5141, .. }));
}

#[test]
fn an_unreadable_entity_list_is_an_error() {
    let text = NbtCompound::new().with("Entities", Nbt::String("x".into()));
    assert!(EntityChunk::decode(&text, "t").is_err());
    let numbers = crate::protocol::NbtList::new(vec![Nbt::Int(1)]).unwrap();
    let numbers = NbtCompound::new().with("Entities", Nbt::List(numbers));
    assert!(EntityChunk::decode(&numbers, "t").is_err());
}
