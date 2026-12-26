//! A world from somewhere else may hold a file of any size. Every file that is read whole is
//! refused over its limit.

use std::path::Path;

use uuid::Uuid;

use super::template::read_structure;
use super::world::{WorldFolder, read_gzip_nbt};
use crate::model::statistics::Statistics;
use crate::storage::file::{MAX_DAT, MAX_JSON};

/// A sparse file of `len` bytes, which takes no disk.
fn sparse(path: &Path, len: u64) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::File::create(path).unwrap().set_len(len).unwrap();
}

fn assert_refused<T>(read: Result<T, impl std::fmt::Display>) {
    let error = read.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(error.contains("size limit"), "{error}");
}

#[test]
fn a_nbt_file_over_the_limit_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("level.dat");
    sparse(&path, MAX_DAT + 1);
    assert_refused(read_gzip_nbt(&path));
    assert_refused(WorldFolder::new(dir.path()).read_level_dat());
}

#[test]
fn a_structure_file_over_the_limit_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.nbt");
    sparse(&path, MAX_DAT + 1);
    assert_refused(read_structure(&path));
}

#[test]
fn player_data_over_the_limit_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let uuid = Uuid::nil();
    sparse(
        &dir.path().join(format!("players/data/{uuid}.dat")),
        MAX_DAT + 1,
    );
    assert_refused(WorldFolder::new(dir.path()).read_player_bytes(uuid));
}

#[test]
fn advancements_over_the_limit_are_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let uuid = Uuid::nil();
    sparse(
        &dir.path().join(format!("players/advancements/{uuid}.json")),
        MAX_JSON + 1,
    );
    assert_refused(WorldFolder::new(dir.path()).read_advancements(uuid));
}

#[test]
fn statistics_over_the_limit_are_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let uuid = Uuid::nil();
    let path = dir.path().join(format!("players/stats/{uuid}.json"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    // Valid but for its size.
    let padding = " ".repeat(usize::try_from(MAX_JSON).unwrap());
    let json = format!(r#"{{"stats":{{"minecraft:custom":{{"minecraft:jump":1}}}}{padding}}}"#);
    std::fs::write(path, json).unwrap();
    let read = WorldFolder::new(dir.path()).read_statistics(uuid);
    assert_eq!(read, Statistics::default());
}
