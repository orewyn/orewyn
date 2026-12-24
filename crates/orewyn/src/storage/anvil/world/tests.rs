//! The folder layout and the region files of a dimension.

use super::*;
use crate::protocol::Nbt;
use crate::storage::anvil::Compression;

#[test]
fn chunks_in_negative_regions_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let world = WorldFolder::new(dir.path());
    let mut regions = world.dimension("minecraft:overworld", true).unwrap();
    let mut nbt = Vec::new();
    NbtCompound::new()
        .with("xPos", Nbt::Int(-33))
        .encode_named("", &mut nbt);
    regions
        .write_chunk(-33, 5, &nbt, Compression::Zlib, 1)
        .unwrap();
    regions
        .write_chunk(40, -1, &nbt, Compression::Lz4, 1)
        .unwrap();
    assert_eq!(regions.chunks().unwrap(), vec![(-33, 5), (40, -1)]);
    let mut again = world.dimension("minecraft:overworld", false).unwrap();
    let c = again.read_nbt(-33, 5).unwrap().unwrap();
    assert_eq!(c.get("xPos"), Some(&Nbt::Int(-33)));
    assert_eq!(again.read_nbt(0, 0).unwrap(), None);
    assert!(
        dir.path()
            .join("dimensions/minecraft/overworld/region/r.-2.0.mca")
            .exists()
    );
}

/// A player who flies far touches region after region: the files do not stay open.
#[test]
fn region_files_that_are_not_used_close() {
    let dir = tempfile::tempdir().unwrap();
    let world = WorldFolder::new(dir.path());
    let mut regions = world.dimension("minecraft:overworld", true).unwrap();
    let far = i32::try_from(regions::OPEN_FILES).unwrap() + 6;
    for r in 0..far {
        let mut nbt = Vec::new();
        NbtCompound::new()
            .with("xPos", Nbt::Int(r * 32))
            .encode_named("", &mut nbt);
        regions
            .write_chunk(r * 32, 0, &nbt, Compression::Zlib, 1)
            .unwrap();
        assert!(regions.open_files() <= regions::OPEN_FILES);
    }
    assert_eq!(regions.open_files(), regions::OPEN_FILES);
    // A file that closed opens again with what was written to it.
    let first = regions.read_nbt(0, 0).unwrap().unwrap();
    assert_eq!(first.get("xPos"), Some(&Nbt::Int(0)));
    assert_eq!(
        regions.chunks().unwrap().len(),
        usize::try_from(far).unwrap()
    );
    assert_eq!(regions.open_files(), regions::OPEN_FILES);
}

#[test]
fn dimension_ids_are_checked() {
    let world = WorldFolder::new("/w");
    assert!(world.dimension_dir("minecraft:the_nether").is_ok());
    assert!(world.dimension_dir("pack:deep/sky").is_ok());
    for bad in ["overworld", "a:../b", "a:", ":b", "A:b", "a:b//c", "a/b:c"] {
        assert!(world.dimension_dir(bad).is_err(), "{bad}");
    }
}
