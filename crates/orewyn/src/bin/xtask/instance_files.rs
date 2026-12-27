//! No file that a running instance writes lies in a crate: a test that writes one changes
//! what every later test starts with, as an `ops.json` turns spawn protection on for all.

use std::path::Path;

use anyhow::{Result, ensure};

/// The files that an instance writes beside itself unless its config names another place.
const WRITTEN: [&str; 5] = [
    "ops.json",
    "whitelist.json",
    "banned-players.json",
    "banned-ips.json",
    "usercache.json",
];

/// Fails if a crate's folder holds one of them, committed or left by a test.
pub(crate) fn check(root: &Path) -> Result<()> {
    let mut found = Vec::new();
    for member in std::fs::read_dir(root.join("crates"))? {
        let member = member?.path();
        found.extend(
            WRITTEN
                .map(|f| member.join(f))
                .into_iter()
                .filter(|f| f.exists()),
        );
    }
    ensure!(
        found.is_empty(),
        "an instance wrote into the checkout: {found:?}. Delete the file, and give the config \
         of the test that wrote it a path in a temporary folder (`ops-file` and the like)"
    );
    Ok(())
}
