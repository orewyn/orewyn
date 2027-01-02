use std::collections::BTreeMap;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};

use super::*;

/// The bytes that the files under `folder` take, a file with several names once.
fn taken(folder: &Path) -> u64 {
    fn walk(path: &Path, files: &mut BTreeMap<u64, u64>) {
        for entry in std::fs::read_dir(path).unwrap() {
            let entry = entry.unwrap();
            let file = entry.metadata().unwrap();
            if file.is_dir() {
                walk(&entry.path(), files);
            } else if entry.file_name() != MANIFEST {
                files.insert(file.ino(), file.len());
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(folder, &mut files);
    files.values().sum()
}

fn read(path: PathBuf) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn an_unchanged_file_takes_its_space_once_and_outlives_the_older_backup() {
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    let backups = dir.path().join("backups");
    put(world.join("region/r.0.0.mca"), "then");
    put(world.join("region/r.1.0.mca"), "kept as it is");
    put(world.join("level.dat"), "level");
    let sources = [source(dir.path())];
    let first = make(&backups, &sources).unwrap();
    // Of the same length, and with the time of the first copy: only the content differs.
    let region = world.join("region/r.0.0.mca");
    let time = std::fs::metadata(&region).unwrap().modified().unwrap();
    put(region.clone(), "next");
    let file = std::fs::File::options().write(true).open(&region).unwrap();
    file.set_modified(time).unwrap();

    pin(&sources).unwrap();
    let second = make(&backups, &sources).unwrap();

    let once = "then".len() + "next".len() + "kept as it is".len() + "level".len();
    assert_eq!(taken(&backups), u64::try_from(once).unwrap());
    // Nothing is shared with the world, which is written in place.
    assert_eq!(std::fs::metadata(&region).unwrap().nlink(), 1);
    assert_eq!(
        std::fs::metadata(world.join("level.dat")).unwrap().nlink(),
        1
    );

    prune(&backups, 1).unwrap();
    assert!(!backups.join(first).exists());
    std::fs::remove_dir_all(&world).unwrap();
    restore(&backups, &second, |_| Some(world.clone())).unwrap();
    assert_eq!(read(region), "next");
    assert_eq!(read(world.join("region/r.1.0.mca")), "kept as it is");
    // A restored world is a copy: writing it leaves the backup as it is.
    put(world.join("region/r.1.0.mca"), "written by the instance");
    let copy = backups.join(second).join("0");
    assert_eq!(read(copy.join("region/r.1.0.mca")), "kept as it is");
}

#[test]
fn a_one_file_world_and_a_database_are_shared_unless_their_mode_differs() {
    let dir = tempfile::tempdir().unwrap();
    let backups = dir.path().join("backups");
    put(dir.path().join("lobby.polar"), "lobby");
    put(dir.path().join("plugins.db"), "rows");
    let source = |name: &str, file: &str, database| BackupSource {
        worlds: vec![name.to_owned()],
        path: dir.path().join(file),
        database,
    };
    let sources = [
        source("orewyn:lobby", "lobby.polar", false),
        source("database", "plugins.db", true),
    ];
    let inode = |name: &str, copy: &str| {
        let file = backups.join(name).join(copy);
        std::fs::metadata(file).unwrap().ino()
    };
    let first = make(&backups, &sources).unwrap();
    let second = make(&backups, &sources).unwrap();
    assert_eq!(inode(&first, "0"), inode(&second, "0"));
    assert_eq!(inode(&first, "1"), inode(&second, "1"));

    // A copy that others may read, as an earlier version made, is not shared on.
    let open = std::fs::Permissions::from_mode(0o666);
    std::fs::set_permissions(backups.join(&second).join("1"), open).unwrap();
    let third = make(&backups, &sources).unwrap();
    assert_eq!(inode(&second, "0"), inode(&third, "0"));
    assert_ne!(inode(&second, "1"), inode(&third, "1"));
}
