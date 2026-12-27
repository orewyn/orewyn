//! A world from somewhere else may hold symbolic links that point out of it. No writer of a
//! world folder writes through one.

#![cfg(unix)]

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use super::level::write_gzip_nbt;
use crate::storage::anvil::{Backup, Compression, RegionFile, SessionLock, links};
use crate::storage::write_atomic;
use crate::wire::NbtCompound;

/// A file outside the world, and a world folder with a link to it under `name`.
struct Planted {
    _outside: tempfile::TempDir,
    world: tempfile::TempDir,
    target: PathBuf,
}

impl Planted {
    fn at(name: &str) -> Self {
        let outside = tempfile::tempdir().unwrap();
        let world = tempfile::tempdir().unwrap();
        let target = outside.path().join("target");
        std::fs::write(&target, "outside").unwrap();
        let link = world.path().join(name);
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        symlink(&target, link).unwrap();
        Self {
            _outside: outside,
            world,
            target,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.world.path().join(name)
    }

    fn assert_target_unchanged(&self) {
        assert_eq!(std::fs::read_to_string(&self.target).unwrap(), "outside");
    }
}

/// The save worked, its file is a file of its own, and nothing outside changed.
fn assert_replaced(planted: &Planted, saved: &Path) {
    planted.assert_target_unchanged();
    assert!(std::fs::symlink_metadata(saved).unwrap().is_file());
}

#[test]
fn an_atomic_write_replaces_a_link_at_its_temporary_name() {
    let planted = Planted::at("a.slime.tmp");
    let path = planted.path("a.slime");
    write_atomic(&path, b"new").unwrap();
    assert_replaced(&planted, &path);
}

#[test]
fn a_nbt_write_replaces_a_link_at_its_temporary_name() {
    let planted = Planted::at("level.dat_new");
    let path = planted.path("level.dat");
    write_gzip_nbt(&path, &NbtCompound::new()).unwrap();
    assert_replaced(&planted, &path);
}

#[test]
fn an_oversized_chunk_replaces_a_link_at_its_temporary_name() {
    let planted = Planted::at("c.0.0.mcc.tmp");
    let mut region = RegionFile::open_or_create(&planted.path("r.0.0.mca")).unwrap();
    let nbt = vec![0; 2 << 20];
    region
        .write_chunk(0, 0, &nbt, Compression::None, 1)
        .unwrap();
    assert_replaced(&planted, &planted.path("c.0.0.mcc"));
}

#[test]
fn a_region_file_that_is_a_link_is_not_opened_for_writing() {
    let planted = Planted::at("r.0.0.mca");
    let path = planted.path("r.0.0.mca");
    assert!(RegionFile::open(&path).is_err());
    assert!(RegionFile::open_or_create(&path).is_err());
    planted.assert_target_unchanged();
}

#[test]
fn a_session_lock_that_is_a_link_is_not_taken() {
    let planted = Planted::at("session.lock");
    assert!(SessionLock::acquire(&planted.path("session.lock")).is_err());
    planted.assert_target_unchanged();
}

#[test]
fn an_upgrade_backup_replaces_a_link_at_its_temporary_name() {
    let planted = Planted::at("upgrade-backup/1/level.partial");
    let file = planted.path("level.dat");
    std::fs::write(&file, "world").unwrap();
    let backup = Backup::new(planted.world.path(), 1);
    backup.keep(&file).unwrap();
    assert_replaced(&planted, &backup.path(Path::new("level.dat")));
}

/// A world whose `region` folder is a link to a folder outside it.
fn linked_region() -> (tempfile::TempDir, tempfile::TempDir) {
    let outside = tempfile::tempdir().unwrap();
    let world = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(world.path().join("data")).unwrap();
    symlink(outside.path(), world.path().join("data/region")).unwrap();
    (world, outside)
}

#[test]
fn a_linked_folder_that_leaves_the_world_is_refused() {
    let (world, outside) = linked_region();
    let error = links::check(world.path(), &[]).unwrap_err().to_string();
    assert!(error.contains("data/region"), "{error}");
    assert!(error.contains("worlds.allowed-links"), "{error}");
    links::check(world.path(), &[outside.path().to_owned()]).unwrap();
}

#[test]
fn a_link_inside_an_allowed_folder_is_checked_too() {
    let (world, outside) = linked_region();
    let elsewhere = tempfile::tempdir().unwrap();
    symlink(elsewhere.path(), outside.path().join("nested")).unwrap();
    let allowed = [outside.path().to_owned()];
    assert!(links::check(world.path(), &allowed).is_err());
}

#[test]
fn links_that_lead_no_write_out_of_the_world_are_followed() {
    let world = tempfile::tempdir().unwrap();
    let outside = tempfile::NamedTempFile::new().unwrap();
    std::fs::create_dir_all(world.path().join("a")).unwrap();
    let link = |to: &Path, name: &str| symlink(to, world.path().join(name)).unwrap();
    link(Path::new("a"), "inside");
    link(Path::new(".."), "a/loop");
    link(outside.path(), "file");
    link(Path::new("/nowhere/at/all"), "dangling");
    links::check(world.path(), &[]).unwrap();
}

#[test]
fn a_folder_that_hides_its_links_but_takes_writes_is_refused() {
    use std::os::unix::fs::PermissionsExt as _;
    let (world, _outside) = linked_region();
    let data = world.path().join("data");
    let mode = |mode| std::fs::set_permissions(&data, std::fs::Permissions::from_mode(mode));
    mode(0o300).unwrap();
    // A user such as root can list the folder all the same, and then finds the link.
    let checked = links::check(world.path(), &[]);
    mode(0o700).unwrap();
    assert!(checked.is_err());
}
