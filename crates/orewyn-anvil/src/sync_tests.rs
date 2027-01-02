//! A crash or a power loss leaves a file old or new: its new content is on disk before it
//! takes the old name, and the name is on disk after.

use std::path::Path;

use super::level::write_gzip_nbt;
use super::upgrade::Backup;
use crate::wire::NbtCompound;
use crate::{Compression, RegionFile};
use orewyn_storage::trace::{Step, take};

/// The steps that put `file`, and nothing else, safely on disk.
pub(crate) fn durable(file: &Path) -> Vec<Step> {
    let mut temp = file.as_os_str().to_owned();
    temp.push(".tmp");
    vec![
        Step::SyncFile(temp.into()),
        Step::Rename(file.to_owned()),
        Step::SyncFolder(file.with_file_name("")),
    ]
}

#[test]
fn a_nbt_file_is_synced_before_it_replaces_the_old_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("level.dat");
    let _ = take();
    write_gzip_nbt(&path, &NbtCompound::new()).unwrap();
    assert_eq!(take(), durable(&path));
}

#[test]
fn a_chunk_file_of_its_own_is_synced_before_it_replaces_the_old_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut region = RegionFile::open_or_create(&dir.path().join("r.0.0.mca")).unwrap();
    let nbt = vec![0; 2 << 20];
    let _ = take();
    region
        .write_chunk(0, 0, &nbt, Compression::None, 1)
        .unwrap();
    let mut expected = durable(&dir.path().join("c.0.0.mcc"));
    let synced = Step::SyncData(dir.path().join("r.0.0.mca"));
    expected.extend([synced.clone(), synced]);
    assert_eq!(take(), expected);
}

#[test]
fn a_backup_and_its_folders_are_on_disk_when_it_is_made() {
    let world = tempfile::tempdir().unwrap();
    let file = world.path().join("level.dat");
    std::fs::write(&file, b"old").unwrap();
    let backup = Backup::new(world.path(), 1);
    let _ = take();
    backup.keep(&file).unwrap();
    let kept = backup.path(Path::new("level.dat"));
    let mut expected = vec![
        Step::SyncFolder(world.path().to_owned()),
        Step::SyncFolder(world.path().join("upgrade-backup")),
    ];
    expected.extend(durable(&kept));
    assert_eq!(take(), expected);
}
