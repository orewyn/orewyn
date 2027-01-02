//! `orewyn restore --world`: single worlds come back and the others stay ([ADR-3752]).

use std::path::Path;

use orewyn::config::Config;
use orewyn::instance::{Parts, restore_parts};
use orewyn::storage::backup::{self, BackupSource};

/// A config whose worlds `a` and `b` have these folders in `dir`.
fn config(dir: &Path, a: &str, b: &str) -> Config {
    let path = |p: &str| dir.join(p).display().to_string();
    let world = |id: &str, kind: &str, folder: &str| {
        format!(
            "[worlds.\"orewyn:{id}\"]\ntype = \"minecraft:{kind}\"\nstorage = \"vanilla:anvil\"\npath = {:?}\n",
            path(folder)
        )
    };
    let text = format!(
        "[worlds]\ndefault = \"orewyn:a\"\n{}{}[backup]\nfolder = {:?}\n[database]\nurl = {:?}\n",
        world("a", "overworld", a),
        world("b", "the_nether", b),
        path("backups"),
        format!("sqlite:{}", path("plugins.db"))
    );
    Config::from_toml(&text).unwrap()
}

fn put(dir: &Path, file: &str, text: &str) {
    let file = dir.join(file);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

fn read(dir: &Path, file: &str) -> String {
    std::fs::read_to_string(dir.join(file)).unwrap()
}

/// A backup of what is in `dir` now: each folder or file with the names that it has.
fn back_up(dir: &Path, sources: &[(&str, &[&str])]) -> String {
    let sources: Vec<BackupSource> = sources
        .iter()
        .map(|(path, worlds)| BackupSource {
            worlds: worlds.iter().map(|&w| w.to_owned()).collect(),
            path: dir.join(path),
            database: *path == "plugins.db",
        })
        .collect();
    let copy = |from: &Path, to: &Path| std::fs::copy(from, to).map(drop);
    backup::create(&dir.join("backups"), &sources, &copy).unwrap()
}

fn worlds(ids: &[&str]) -> Parts {
    Parts {
        worlds: ids.iter().map(|&id| id.to_owned()).collect(),
        ..Parts::default()
    }
}

#[test]
fn a_restore_of_one_world_leaves_the_other_and_the_database() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path();
    let files = ["a/level.dat", "b/level.dat", "plugins.db"];
    for file in files {
        put(at, file, "then");
    }
    let name = back_up(
        at,
        &[
            ("a", &["orewyn:a"]),
            ("b", &["orewyn:b"]),
            ("plugins.db", &["database"]),
        ],
    );
    for file in files {
        put(at, file, "now");
    }
    let config = config(at, "a", "b");
    let restore = |parts: &Parts| restore_parts(&config, &name, parts, |line| panic!("{line}"));

    let refused = restore(&worlds(&["orewyn:a", "orewyn:c"])).unwrap_err();
    assert!(refused.to_string().contains("orewyn:c"), "{refused}");
    assert_eq!(files.map(|f| read(at, f)), ["now", "now", "now"]);

    let done = restore(&worlds(&["orewyn:a"])).unwrap();
    assert_eq!(files.map(|f| read(at, f)), ["then", "now", "now"]);
    let previous = done[0].previous.as_ref().unwrap();
    assert_eq!(read(previous, "level.dat"), "now");

    let database = Parts {
        database: true,
        ..Parts::default()
    };
    restore(&database).unwrap();
    assert_eq!(files.map(|f| read(at, f)), ["then", "now", "then"]);
}

#[test]
fn worlds_that_share_a_folder_are_named_before_they_change() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path();
    put(at, "shared/level.dat", "then");
    let name = back_up(at, &[("shared", &["orewyn:a", "orewyn:b"])]);
    put(at, "shared/level.dat", "now");
    let mut said = Vec::new();

    let say = |line: &str| said.push((line.to_owned(), read(at, "shared/level.dat")));
    let config = config(at, "shared", "shared");
    restore_parts(&config, &name, &worlds(&["orewyn:a"]), say).unwrap();

    assert_eq!(read(at, "shared/level.dat"), "then");
    let [(line, then)] = said.as_slice() else {
        panic!("{said:?}");
    };
    assert!(line.contains("orewyn:b"), "{line}");
    assert_eq!(then, "now");
}

#[test]
fn a_folder_that_holds_more_worlds_than_its_copy_is_not_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path();
    put(at, "a/level.dat", "then");
    put(at, "b/level.dat", "then");
    let name = back_up(at, &[("a", &["orewyn:a"]), ("b", &["orewyn:b"])]);
    put(at, "a/level.dat", "now");
    // `b` moved into the folder of `a` since the backup.
    let config = config(at, "a", "a/b");

    let refused = restore_parts(&config, &name, &worlds(&["orewyn:a"]), |_| {}).unwrap_err();

    assert!(refused.to_string().contains("orewyn:b"), "{refused}");
    assert_eq!(read(at, "a/level.dat"), "now");
}
