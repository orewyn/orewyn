//! Where a run reads the vanilla data from.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The data folder of the run: the one that `OREWYN_DATA_DIR` names, else the
/// one beside the sources of the harness. A git dependency has no data beside
/// its sources, so `cargo orewyn test` sets the variable
/// ([ADR-0481](../../../docs/adr/ADR-0481-the-harness-takes-the-data-folder-from-the-environment.md)).
///
/// # Errors
///
/// A folder that does not exist.
pub fn folder(named: Option<OsString>) -> Result<PathBuf, String> {
    let dir = named.map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"),
        PathBuf::from,
    );
    if dir.is_dir() {
        return Ok(dir);
    }
    Err(format!(
        "no vanilla data in {}: run `cargo xtask extract-data` in a checkout of orewyn, \
         then set OREWYN_DATA_DIR to its `data/vanilla`",
        dir.display()
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test fails by panicking")]
    use super::*;

    #[test]
    fn the_named_folder_wins() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().to_path_buf();
        assert_eq!(folder(Some(dir.clone().into())), Ok(dir));
    }

    #[test]
    fn a_folder_without_data_says_how_to_name_one() {
        let said = folder(Some("/no/such/folder".into())).err();
        assert!(said.is_some_and(|e| e.contains("OREWYN_DATA_DIR")));
    }
}
