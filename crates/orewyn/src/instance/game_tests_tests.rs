#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::json;

use super::{Folder, Pack, file};

#[test]
fn an_id_cannot_leave_its_folder() {
    let root = Path::new("data");
    assert_eq!(
        file(root, "acme:a/b", "structure", "nbt"),
        Some(root.join("acme/structure/a/b.nbt"))
    );
    for id in [
        "..:a", "a:../b", "a:b/../c", "a:/etc", "a:", "A:b", "a:b\\c",
    ] {
        assert_eq!(file(root, id, "structure", "nbt"), None, "{id}");
    }
}

#[test]
fn a_broken_zip_has_no_files_and_a_long_file_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let broken = folder.path().join("broken.zip");
    std::fs::write(&broken, "not a zip").unwrap();
    let pack = Pack::at(broken).unwrap();
    assert!(pack.read(Path::new("data/a"), 8).is_none());
    std::fs::write(folder.path().join("long"), "123456789").unwrap();
    let pack = Pack::at(folder.path().to_owned()).unwrap();
    assert!(pack.read(Path::new("long"), 8).unwrap().is_err());
    assert_eq!(
        pack.read(Path::new("long"), 9).unwrap().unwrap(),
        b"123456789"
    );
}

/// The depth is bounded, and so is the number of environments in all (CWE-400).
#[test]
fn an_environment_takes_a_bounded_number_of_others() {
    let folder = Folder {
        world: None,
        vanilla: PathBuf::new(),
        read_only: true,
        data_version: 0,
        kept: Mutex::default(),
    };
    let of = |parts: usize| {
        let part = json!({"type": "weather", "weather": "rain"});
        folder.conditions(&json!({"type": "all_of", "definitions": vec![part; parts]}))
    };
    assert_eq!(of(255).map(|c| c.len()), Some(255));
    assert_eq!(of(256), None);
}
