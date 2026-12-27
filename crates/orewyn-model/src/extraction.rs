//! Which `cargo xtask extract-data` wrote a folder of vanilla data.
//!
//! The data is not in git, so a change to the extraction leaves the data of every other
//! checkout stale. `extract-data` records a hash of its own sources beside what it writes,
//! and whatever reads the data calls [`check`] first
//! ([ADR-0411](../../../docs/adr/ADR-0411-stale-vanilla-data-is-refused.md)).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use sha2::{Digest, Sha256};

/// The file of `data/vanilla/<version>/` that holds the hash.
const STAMP: &str = "extraction.sha256";

macro_rules! sources {
    ($($path:literal),+ $(,)?) => {
        [$(($path, include_str!($path))),+]
    };
}

/// Every file that decides what `extract-data` writes; a test holds the list complete.
const SOURCES: [(&str, &str); 17] = sources![
    "../../orewyn/src/bin/xtask/extract_data/copy.rs",
    "../../orewyn/src/bin/xtask/extract_data/generator.rs",
    "../../orewyn/src/bin/xtask/extract_data/light.rs",
    "../../orewyn/src/bin/xtask/extract_data/mod.rs",
    "../../orewyn/src/bin/xtask/extract_data/mojang.rs",
    "../../orewyn/src/bin/xtask/extract_data/network.rs",
    "../../orewyn/src/bin/xtask/extract_data/structures.rs",
    "../../orewyn/src/bin/xtask/extract_data/typed.rs",
    "../../orewyn/java/BehaviourReport.java",
    "../../orewyn/java/BlockEntityReport.java",
    "../../orewyn/java/BlockReport.java",
    "../../orewyn/java/CollisionReport.java",
    "../../orewyn/java/LightOracle.java",
    "../../orewyn/java/LightReport.java",
    "../../orewyn/java/PathReport.java",
    "../../orewyn/java/SpawnReport.java",
    "../../../schema/java/registries.toml",
];

static FINGERPRINT: LazyLock<String> = LazyLock::new(|| {
    let mut hash = Sha256::new();
    for (_, text) in SOURCES {
        hash.update(text);
    }
    hash.finalize().iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    })
});

/// The data was written by another version of the extraction.
#[derive(Debug, thiserror::Error)]
#[error(
    "{} was written by another version of the data extraction: run `cargo xtask extract-data`",
    .0.display()
)]
pub struct Stale(PathBuf);

/// Refuses the extracted data in `version_dir` (`data/vanilla/<version>`) that another
/// version of the extraction wrote. A folder without `version.json`, which every extraction
/// writes, holds no extraction: missing data is for its reader to report.
///
/// # Errors
///
/// [`Stale`] when the recorded hash is absent or differs.
pub fn check(version_dir: &Path) -> Result<(), Stale> {
    let current = std::fs::read_to_string(version_dir.join(STAMP))
        .is_ok_and(|hash| hash.trim() == *FINGERPRINT);
    if current || !version_dir.join("version.json").exists() {
        return Ok(());
    }
    Err(Stale(version_dir.to_owned()))
}

/// Records in `version_dir` that this extraction wrote it. Call it last, so that an
/// extraction that stopped half way reads as stale.
///
/// # Errors
///
/// When the file cannot be written.
pub fn record(version_dir: &Path) -> std::io::Result<()> {
    std::fs::write(version_dir.join(STAMP), format!("{}\n", *FINGERPRINT))
}

#[cfg(test)]
mod tests;
