//! Reading a config file, and writing a fresh one with every key at its default.

use std::fmt::Write as _;
use std::path::Path;

use crate::config::{Config, ConfigError, KEYS, default_of, upgrade, write_private};

impl Config {
    /// Reads and checks a config file.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read, is not valid TOML, or has a bad value.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
            path: path.to_owned(),
            source,
        })?;
        let (file, upgraded_from) = upgrade::read(&text)?;
        let mut config = Self::from_file(file)?;
        config.upgraded_from = upgraded_from;
        config.source = Some(path.to_owned());
        Ok(config)
    }

    /// Parses and checks TOML text, of this or an older version.
    ///
    /// # Errors
    ///
    /// Fails if the text is not valid TOML or has a bad value.
    pub fn from_toml(text: &str) -> Result<Self, ConfigError> {
        Self::from_file(upgrade::read(text)?.0)
    }

    /// Reads the config file at `path`, or, when there is none, writes one
    /// with every key at its default, each with its doc as a comment.
    /// Returns the config and whether the file was created.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or written, or has a bad value.
    pub fn load_or_create(path: &Path) -> Result<(Self, bool), ConfigError> {
        let created = create_missing(path, default_file_text)?;
        Self::load(path).map(|c| (c, created))
    }

    /// [`Config::load_or_create`] over the `server.properties` at `properties`
    /// ([`Config::load_beside`]). Where that file is there, the new config file
    /// sets only `config-version`, so that the properties apply.
    ///
    /// # Errors
    ///
    /// As [`Config::load_or_create`] and [`Config::load_beside`].
    pub fn load_or_create_beside(
        path: &Path,
        properties: &Path,
    ) -> Result<(Self, bool), ConfigError> {
        let created = create_missing(path, || {
            if properties.is_file() {
                commented_file_text()
            } else {
                default_file_text()
            }
        })?;
        Self::load_beside(path, properties).map(|c| (c, created))
    }
}

/// Writes `text` to `path` when there is no file, and says whether it did.
fn create_missing(path: &Path, text: impl FnOnce() -> String) -> Result<bool, ConfigError> {
    if path.exists() {
        return Ok(false);
    }
    let write_error = |source| ConfigError::Write {
        path: path.to_owned(),
        source,
    };
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(write_error)?;
    }
    write_private(path, &text()).map_err(write_error)?;
    Ok(true)
}

/// [`default_file_text`] with every key but `config-version` as a comment.
fn commented_file_text() -> String {
    let mut out = String::from(
        "# Orewyn config. A key that is a comment takes its value from\n\
         # server.properties, else the default shown.\n",
    );
    for line in default_file_text().lines().skip(1) {
        if !line.is_empty() && !line.starts_with(['#', '[']) && !line.starts_with("config-version")
        {
            out.push_str("# ");
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// The text of a config file with every key at its default, in the order of
/// [`KEYS`], each after its doc as a comment. Keys of a table follow their
/// `[table]` header.
#[must_use]
pub fn default_file_text() -> String {
    let mut out = String::from("# Orewyn config. Every key is shown at its default.\n");
    let mut table = None;
    for key in KEYS.iter().copied().flatten() {
        let (section, name) = key
            .name
            .split_once('.')
            .map_or((None, key.name), |(t, n)| (Some(t), n));
        if section != table {
            if let Some(t) = section {
                let _ = write!(out, "\n[{t}]\n");
            }
            table = section;
        }
        if let Some(value) = default_of(key.name) {
            let _ = write!(out, "\n# {}\n{name} = {value}\n", key.doc);
        }
    }
    out
}
