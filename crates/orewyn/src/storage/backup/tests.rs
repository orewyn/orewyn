#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use super::*;

fn source(dir: &Path) -> BackupSource {
    BackupSource {
        worlds: vec!["orewyn:world".to_owned()],
        path: dir.join("world"),
        database: false,
    }
}

fn make(folder: &Path, sources: &[BackupSource]) -> io::Result<String> {
    create(folder, sources, &|from, to| {
        std::fs::copy(from, to).map(drop)
    })
}

fn put(path: PathBuf, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn a_restore_brings_the_files_back_and_keeps_what_was_there() {
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    let backups = dir.path().join("backups");
    put(world.join("region/r.0.0.mca"), "then");
    put(world.join("session.lock"), "lock");

    let name = make(&backups, &[source(dir.path())]).unwrap();
    put(world.join("region/r.0.0.mca"), "now");
    let done = restore(&backups, &name, |_| Some(world.clone())).unwrap();

    let read = |p: PathBuf| std::fs::read_to_string(p).unwrap();
    assert_eq!(read(world.join("region/r.0.0.mca")), "then");
    assert!(!world.join("session.lock").exists());
    let previous = done[0].previous.as_ref().unwrap();
    assert_eq!(read(previous.join("region/r.0.0.mca")), "now");
}

#[test]
fn only_complete_backups_are_listed_and_the_oldest_are_pruned() {
    let dir = tempfile::tempdir().unwrap();
    let backups = dir.path().join("backups");
    put(dir.path().join("world/level.dat"), "x");
    let made: Vec<String> = (0..3)
        .map(|_| make(&backups, &[source(dir.path())]).unwrap())
        .collect();
    std::fs::create_dir(backups.join("2000-01-01_00-00-00.partial")).unwrap();
    std::fs::create_dir(backups.join("mine")).unwrap();

    assert_eq!(list(&backups).unwrap(), made);
    prune(&backups, 1).unwrap();
    assert_eq!(list(&backups).unwrap(), made[2..]);
    assert!(backups.join("mine").exists());
}

#[test]
fn a_name_that_is_no_backup_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let error = restore(&dir.path().join("backups"), "../world", |_| None).unwrap_err();
    assert!(error.to_string().contains("no backup"), "{error}");
}

#[test]
fn a_world_that_is_not_there_yet_does_not_shift_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let backups = dir.path().join("backups");
    let later = BackupSource {
        worlds: vec!["orewyn:later".to_owned()],
        path: dir.path().join("later"),
        database: false,
    };
    put(dir.path().join("world/level.dat"), "x");
    let name = make(&backups, &[later, source(dir.path())]).unwrap();
    let world = dir.path().join("world");
    let done = restore(&backups, &name, |id| {
        (id == "orewyn:world").then(|| world.clone())
    });
    assert_eq!(done.unwrap().len(), 1);
    assert!(world.join("level.dat").is_file());
}

#[cfg(unix)]
#[test]
fn a_linked_world_is_copied_and_a_link_inside_one_fails_the_backup() {
    let dir = tempfile::tempdir().unwrap();
    let backups = dir.path().join("backups");
    put(dir.path().join("disk/level.dat"), "x");
    let link = std::os::unix::fs::symlink::<PathBuf, PathBuf>;
    link(dir.path().join("disk"), dir.path().join("world")).unwrap();
    let name = make(&backups, &[source(dir.path())]).unwrap();
    assert!(backups.join(name).join("0/level.dat").is_file());

    link(dir.path().join("disk"), dir.path().join("disk/again")).unwrap();
    let error = make(&backups, &[source(dir.path())]).unwrap_err();
    assert!(error.to_string().contains("again"), "{error}");
}

#[test]
fn a_restored_database_does_not_get_the_log_of_the_one_it_replaces() {
    let dir = tempfile::tempdir().unwrap();
    let backups = dir.path().join("backups");
    let file = dir.path().join("plugins.db");
    let database = BackupSource {
        worlds: vec!["database".to_owned()],
        path: file.clone(),
        database: true,
    };
    put(file.clone(), "then");
    let name = make(&backups, &[database]).unwrap();
    put(file.clone(), "now");
    put(dir.path().join("plugins.db-wal"), "log");

    let done = restore(&backups, &name, |_| Some(file.clone())).unwrap();

    assert_eq!(std::fs::read_to_string(&file).unwrap(), "then");
    assert!(!dir.path().join("plugins.db-wal").exists());
    let mut kept = done[0].previous.clone().unwrap().into_os_string();
    kept.push("-wal");
    assert_eq!(std::fs::read_to_string(kept).unwrap(), "log");
}

#[test]
fn a_pinned_backup_holds_the_files_of_the_moment_it_was_pinned() {
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    let backups = dir.path().join("backups");
    let player = world.join("players/data/ann.dat");
    put(player.clone(), "empty pockets");
    put(world.join("region/r.0.0.mca"), "a full chest");

    let sources = [source(dir.path())];
    pin(&sources).unwrap();
    // While the copy runs, players still leave: their files are replaced.
    crate::storage::file::write_atomic(&player, b"the items of the chest").unwrap();
    crate::storage::file::write_atomic(&world.join("players/data/bob.dat"), b"new").unwrap();
    let name = make(&backups, &sources).unwrap();

    let copy = backups.join(name).join("0");
    let read = |p: PathBuf| std::fs::read_to_string(p).unwrap();
    assert_eq!(read(copy.join("players/data/ann.dat")), "empty pockets");
    assert_eq!(read(copy.join("region/r.0.0.mca")), "a full chest");
    assert!(!copy.join("players/data/bob.dat").exists());
    assert!(!copy.join("orewyn-snapshot").exists());
    assert!(!world.join("orewyn-snapshot").exists());
}

#[test]
fn a_manifest_over_the_limit_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let backups = dir.path().join("backups");
    let manifest = backups.join("a").join(MANIFEST);
    put(manifest.clone(), "");
    std::fs::OpenOptions::new()
        .write(true)
        .open(manifest)
        .unwrap()
        .set_len(crate::storage::file::MAX_JSON + 1)
        .unwrap();
    let error = restore(&backups, "a", |_| None).err().unwrap();
    assert!(error.to_string().contains("size limit"), "{error}");
}

#[cfg(unix)]
mod sharing;
