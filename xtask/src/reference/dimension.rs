//! The dimension that a reference run records.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// One dimension of the vanilla server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dimension {
    /// The value of `--dimension`.
    pub name: &'static str,
    /// The ID in commands and world folders.
    pub id: &'static str,
    /// The folder under `reference/`; empty for the overworld, which came first.
    folder: &'static str,
}

impl Dimension {
    const ALL: [Self; 3] = [
        Self {
            name: "overworld",
            id: "minecraft:overworld",
            folder: "",
        },
        Self {
            name: "nether",
            id: "minecraft:the_nether",
            folder: "the_nether",
        },
        Self {
            name: "end",
            id: "minecraft:the_end",
            folder: "the_end",
        },
    ];

    /// The dimension of `--dimension`, the overworld when the flag is absent.
    pub fn parse(name: Option<&str>) -> Result<Self> {
        let name = name.unwrap_or("overworld");
        Self::ALL
            .into_iter()
            .find(|d| d.name == name)
            .with_context(|| format!("unknown dimension {name:?}: overworld, nether or end"))
    }

    /// Where the sets of this dimension go, under `data/vanilla/<version>`.
    pub fn reference_dir(self, vanilla: &Path) -> PathBuf {
        vanilla.join("reference").join(self.folder)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use super::*;

    #[test]
    fn the_overworld_keeps_its_folder_and_the_others_have_their_own() {
        let dir = |name| {
            Dimension::parse(name)
                .unwrap()
                .reference_dir(Path::new("v"))
        };
        assert_eq!(dir(None), Path::new("v/reference"));
        assert_eq!(dir(Some("nether")), Path::new("v/reference/the_nether"));
        assert_eq!(dir(Some("end")), Path::new("v/reference/the_end"));
        assert!(Dimension::parse(Some("moon")).is_err());
    }
}
