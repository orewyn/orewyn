//! The storage knows only Anvil's region files unless its caller hands it another format.

use orewyn_anvil::{AnvilStorage, RegionFile};
use orewyn_model::model::world_storage::WorldStorage as _;

use crate::helpers::{VERSION, codec, overworld};

/// A folder of another format is refused also when that format is not linked: reading past
/// its files would generate the world again over what they hold.
#[test]
fn a_folder_with_linear_region_files_is_refused_without_the_linear_format() {
    let dir = tempfile::tempdir().unwrap();
    let region = dir.path().join("dimensions/minecraft/overworld/region");
    std::fs::create_dir_all(&region).unwrap();
    std::fs::write(region.join("r.0.0.linear"), b"").unwrap();
    let storage = AnvilStorage::new(codec(VERSION)).with_region_format(RegionFile::FORMAT);

    let path = dir.path().to_str().unwrap();
    let error = storage
        .open("orewyn:world", path, &overworld())
        .unwrap_err();

    assert!(error.contains("holds .linear region files"), "{error}");
}
