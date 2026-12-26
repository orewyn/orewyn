//! The restore of a backup: any bytes as its manifest are restored or refused, never a
//! panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::storage::backup::restore;
use orewyn_fuzz::{put, scratch};

fuzz_target!(|data: &[u8]| {
    let root = scratch("backup-restore");
    put(&root, "backups/b/orewyn-backup.toml", data);
    put(&root, "backups/b/0/level.dat", b"level");
    put(&root, "backups/b/1", b"database");
    // Two places to restore to, whatever else the manifest names.
    let _ = restore(&root.join("backups"), "b", |id| {
        ["world", "data"]
            .contains(&id)
            .then(|| root.join("restored").join(id))
    });
});
