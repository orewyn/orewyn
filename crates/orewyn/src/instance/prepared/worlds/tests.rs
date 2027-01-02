use std::fmt::Debug;
use std::path::PathBuf;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::*;
use crate::instance::prepared::sections::{BIOMES, Section};
use crate::vanilla::blocks::read_biomes;

/// A data folder with no prepared file, and the vanilla data of this checkout.
fn data() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla")).join(VERSION_NAME)
}

/// The table as the file gives it back: written by one call, decoded by the next.
fn kept<T: Serialize + DeserializeOwned>(section: &Section<T>, made: T) -> T {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(VERSION_NAME)).unwrap();
    keep(dir.path(), section, || Ok(made)).unwrap();
    keep(dir.path(), section, || {
        anyhow::bail!("the file has no section")
    })
    .unwrap()
}

fn equal<T: Serialize + DeserializeOwned + PartialEq + Debug>(
    section: &Section<T>,
    read: impl Fn() -> T,
) {
    assert_eq!(kept(section, read()), read());
}

#[test]
fn the_tables_of_worlds_of_the_file_equal_those_of_the_json_files() {
    let data = data();
    equal(&SPAWN, || SpawnFiles::read(&data).unwrap());
    equal(&BIOMES, || read_biomes(&data));
    equal(&PATHS, || {
        let text = std::fs::read_to_string(data.join("reports/path.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    });
}
