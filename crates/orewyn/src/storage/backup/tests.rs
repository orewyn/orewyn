#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use super::*;

fn source(dir: &Path) -> BackupSource {
    BackupSource {
        worlds: vec!["orewyn:world".to_owned()],
        path: dir.join("world"),
    }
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

    let name = create(&backups, &[source(dir.path())]).unwrap();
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
        .map(|_| create(&backups, &[source(dir.path())]).unwrap())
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
    };
    put(dir.path().join("world/level.dat"), "x");
    let name = create(&backups, &[later, source(dir.path())]).unwrap();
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
    let name = create(&backups, &[source(dir.path())]).unwrap();
    assert!(backups.join(name).join("0/level.dat").is_file());

    link(dir.path().join("disk"), dir.path().join("disk/again")).unwrap();
    let error = create(&backups, &[source(dir.path())]).unwrap_err();
    assert!(error.to_string().contains("again"), "{error}");
}
