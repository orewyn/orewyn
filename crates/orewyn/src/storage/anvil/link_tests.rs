//! A world from somewhere else may hold symbolic links that point out of it. No writer of a
//! world folder writes through one.

#![cfg(unix)]

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use super::level::write_gzip_nbt;
use crate::storage::anvil::{Backup, Compression, RegionFile, SessionLock};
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
