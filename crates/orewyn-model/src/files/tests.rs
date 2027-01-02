#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use super::trace::{Step, take};
use super::*;

#[test]
fn replaces_the_file_and_leaves_no_temporary() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("worlds/a.polar");
    write_atomic(&path, b"one").unwrap();
    write_atomic(&path, b"two").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"two");
    assert!(!temp_path(&path).unwrap().exists());
}

#[test]
fn a_failed_write_keeps_the_old_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a");
    write_atomic(&path, b"one").unwrap();
    // A folder where the temporary file must go makes the write fail.
    std::fs::create_dir(temp_path(&path).unwrap()).unwrap();
    assert!(write_atomic(&path, b"two").is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"one");
}

#[test]
#[cfg(unix)]
fn the_name_of_each_new_folder_is_synced() {
    let dir = tempfile::tempdir().unwrap();
    let _ = take();
    create_dir_synced(&dir.path().join("a/b")).unwrap();
    assert_eq!(
        take(),
        [
            Step::SyncFolder(dir.path().to_owned()),
            Step::SyncFolder(dir.path().join("a")),
        ]
    );
}
