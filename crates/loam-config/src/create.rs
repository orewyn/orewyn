//! Writing a fresh config file with every key at its default.

use std::fmt::Write as _;
use std::path::Path;

use crate::{Config, ConfigError, ConfigFile, KEYS};

impl Config {
    /// Reads the config file at `path`, or, when there is none, writes one
    /// with every key at its default, each with its doc as a comment.
    /// Returns the config and whether the file was created.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or written, or has a bad value.
    pub fn load_or_create(path: &Path) -> Result<(Self, bool), ConfigError> {
        if path.exists() {
            return Self::load(path).map(|c| (c, false));
        }
        let write_error = |source| ConfigError::Write {
            path: path.to_owned(),
            source,
        };
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(write_error)?;
        }
        std::fs::write(path, default_file_text()).map_err(write_error)?;
        Self::load(path).map(|c| (c, true))
    }
}

/// The text of a config file with every key at its default, in the order of
/// [`KEYS`], each after its doc as a comment.
#[must_use]
pub fn default_file_text() -> String {
    let table = toml::Table::try_from(ConfigFile::default()).unwrap_or_default();
    let mut out = String::from("# Loam config. Every key is shown at its default.\n");
    for key in KEYS {
        if let Some(value) = table.get(key.name) {
            let _ = write!(out, "\n# {}\n{} = {value}\n", key.doc, key.name);
        }
    }
    out
}
