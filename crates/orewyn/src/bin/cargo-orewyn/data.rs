//! The vanilla data that the tests of a plugin read.

use std::path::{Path, PathBuf};

use anyhow::Result;

/// The variable that the test harness reads.
pub const VARIABLE: &str = "OREWYN_DATA_DIR";

/// The value of [`VARIABLE`] for `cargo test`, or `None` to leave the harness
/// with the data beside the SDK's sources. `own` is the checkout that built
/// this binary ([ADR-0481](../../../../docs/adr/ADR-0481-the-harness-takes-the-data-folder-from-the-environment.md)).
pub fn folder(named: Option<PathBuf>, sdk: Option<&Path>, own: &Path) -> Result<Option<PathBuf>> {
    // The tests run in the crate's folder, not in the author's.
    if let Some(dir) = named {
        return Ok(Some(std::path::absolute(dir)?));
    }
    let data = |root: &Path| root.join("data/vanilla");
    if sdk.is_some_and(|root| data(root).is_dir()) {
        return Ok(None);
    }
    Ok(Some(data(own)).filter(|d| d.is_dir()))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test fails by panicking")]
    use super::*;

    #[test]
    fn a_git_dependency_gets_the_data_of_this_checkout() {
        let temp = tempfile::tempdir().unwrap();
        let (git, own) = (temp.path().join("git"), temp.path().join("own"));
        std::fs::create_dir_all(own.join("data/vanilla")).unwrap();
        let found = folder(None, Some(&git), &own).unwrap();
        assert_eq!(found, Some(own.join("data/vanilla")));
        // A path dependency with data keeps its own.
        std::fs::create_dir_all(git.join("data/vanilla")).unwrap();
        assert_eq!(folder(None, Some(&git), &own).unwrap(), None);
    }

    #[test]
    fn the_folder_of_the_author_wins_and_is_absolute() {
        let found = folder(Some("vanilla".into()), None, Path::new("/own"));
        assert!(found.unwrap().unwrap().is_absolute());
    }
}
