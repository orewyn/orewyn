//! The tag and recipe files of the vanilla data, before packs and before tags are resolved.

use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::classify::{File, classify};
use crate::walk::walk;

/// Every file under `tags/` and `recipe/` of an extraction, under its name, such as
/// `data/minecraft/tags/item/planks.json`, as compact JSON text. A caller may keep it, so
/// that a later start opens none of the files.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VanillaFiles(pub(crate) Vec<(Box<str>, Box<str>)>);

impl VanillaFiles {
    /// Reads the files of `version`, a folder such as `data/vanilla/26.4.1`. A folder that
    /// is not there gives nothing.
    ///
    /// # Errors
    ///
    /// When a file cannot be read or is no JSON.
    pub fn read(version: &Path) -> io::Result<Self> {
        let mut found = Vec::new();
        for folder in ["tags", "recipe"] {
            let name = format!("data/minecraft/{folder}");
            walk(&version.join(&name), &name, &mut found)?;
        }
        let mut files = Vec::new();
        for (name, path) in found {
            if !matches!(
                classify(&name),
                Some(File::Tag { .. } | File::Recipe { .. })
            ) {
                continue;
            }
            let json: Value = serde_json::from_slice(&std::fs::read(&path)?)
                .map_err(|e| io::Error::other(format!("{}: {e}", path.display())))?;
            files.push((name.into(), json.to_string().into()));
        }
        Ok(Self(files))
    }
}
