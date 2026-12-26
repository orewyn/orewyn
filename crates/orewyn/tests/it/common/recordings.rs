//! What a test does without a vanilla recording: it skips and says so, and in the full
//! `cargo xtask check`, which sets `OREWYN_PARITY_REQUIRE`, it fails
//! ([ADR-0198](../../../../../docs/adr/ADR-0198-the-full-check-requires-every-recording.md)).
//! `orewyn` includes this file too.
#![allow(dead_code, reason = "each test binary uses a part of this module")]

use std::path::{Path, PathBuf};

/// Skips the caller's test, or a part of it, for a recording that is not there. `why` names
/// the recording and the command that records it.
pub fn skip(why: &str) {
    assert!(std::env::var_os("OREWYN_PARITY_REQUIRE").is_none(), "{why}");
    eprintln!("skipped: {why}");
}

/// The recorded upgrades, one directory for each old version.
pub fn upgrades() -> Vec<PathBuf> {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1/reference/upgrade");
    let mut out: Vec<PathBuf> = std::fs::read_dir(&root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("manifest.json").is_file())
        .collect();
    out.sort();
    if out.is_empty() {
        skip(&format!(
            "no reference worlds in {} (run `cargo xtask reference-upgrades --accept-eula`)",
            root.display()
        ));
    }
    out
}
