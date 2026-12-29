//! The `server.properties` of the working folder under the config file, at each
//! start ([ADR-2818](../../../docs/adr/ADR-2818-the-config-wins-over-server-properties.md)).

use std::collections::BTreeSet;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use toml::Table;

use crate::config::cluster::InstanceMode;
use crate::config::import::{self, Overlay};
use crate::config::{Config, ConfigError, ConfigFile, secrets, upgrade};

/// What a start did with `server.properties`. Its names are those of
/// properties, never a value.
#[derive(Clone, PartialEq, Eq)]
pub struct ServerProperties {
    /// The file.
    pub path: PathBuf,
    /// The properties whose value the instance uses.
    pub applied: BTreeSet<&'static str>,
    /// The properties that the config file hides.
    pub hidden: BTreeSet<&'static str>,
    /// The properties that are not applied, or applied with a change, each with why.
    pub notes: Vec<(String, String)>,
    /// Whether an RCON password or a management secret of the file is used.
    pub secret: bool,
    /// The file as the start read it, which a reload joins again.
    text: String,
}

/// The text holds passwords.
impl fmt::Debug for ServerProperties {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServerProperties")
            .field("path", &self.path)
            .field("applied", &self.applied)
            .field("hidden", &self.hidden)
            .finish_non_exhaustive()
    }
}

impl Config {
    /// Reads the config file at `path`, over the `server.properties` at
    /// `properties` when the instance is standalone and the file is there.
    /// Nothing is written to `properties`.
    ///
    /// # Errors
    ///
    /// As [`Config::load`], and when `properties` cannot be read or has a value
    /// that is not allowed.
    pub fn load_beside(path: &Path, properties: &Path) -> Result<Self, ConfigError> {
        let read = |path: &Path| {
            std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
                path: path.to_owned(),
                source,
            })
        };
        let text = read(path)?;
        let (file, upgraded_from) = upgrade::read(&text)?;
        let found = match read(properties) {
            Err(ConfigError::Read { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
                None
            }
            // Another mode does not read the file, so it may be anything.
            _ if file.mode != InstanceMode::Standalone => None,
            found => Some(found?),
        };
        let mut config = match found {
            Some(found) => join(&text, &file, properties, found)?,
            None => Self::from_file(file)?,
        };
        config.upgraded_from = upgraded_from;
        config.source = Some(path.to_owned());
        Ok(config)
    }

    /// [`Config::from_toml`] over the `server.properties` that the start read,
    /// for a config file that is read again while the instance runs.
    ///
    /// # Errors
    ///
    /// As [`Config::from_toml`].
    pub fn from_toml_over(
        text: &str,
        start: Option<&ServerProperties>,
    ) -> Result<Self, ConfigError> {
        let (file, _) = upgrade::read(text)?;
        match start {
            Some(start) if file.mode == InstanceMode::Standalone => {
                join(text, &file, &start.path, start.text.clone())
            }
            _ => Self::from_file(file),
        }
    }
}

/// The config of the file `toml`, parsed as `own`, over the properties `text`.
fn join(toml: &str, own: &ConfigFile, path: &Path, text: String) -> Result<Config, ConfigError> {
    let (held, ..) = upgrade::upgraded(toml)?;
    let dir = path.parent().unwrap_or(path);
    let Overlay {
        held,
        out,
        sets,
        mut notes,
    } = import::overlay(dir, &text, held);
    let mut joined: Table = held.clone();
    let (mut applied, mut hidden) = (BTreeSet::new(), BTreeSet::new());
    let mut given = Vec::new();
    // The secret and the file that holds it are one value.
    let own_secret = ["secret", "secret-file"]
        .iter()
        .any(|key| import::get(&held, &["management", key]).is_some());
    for (key, property) in sets {
        let secret = own_secret && key == ["management", "secret"];
        match import::get(&out, &key) {
            Some(value) if !secret && import::get(&held, &key).is_none() => {
                import::set(&mut joined, &key, value.clone());
                applied.insert(property);
                given.push((key.join("."), property));
            }
            _ => {
                hidden.insert(property);
            }
        }
    }
    // A note on a property that the config file hides would tell of no change.
    notes.retain(|(name, _)| !hidden.contains(name.as_str()));
    // The values are typed by the mapping, so only the checks can refuse them.
    let file: ConfigFile = joined.try_into().map_err(|e| ConfigError::parse(&e, ""))?;
    let mut config = Config::from_file(file).map_err(|e| name_property(e, &given, path))?;
    let used = |key: &str| given.iter().any(|(given, _)| given == key);
    let secret = (config.rcon.is_some() && used("rcon.password"))
        || (config.management.is_some() && used("management.secret"));
    // Only what the config file itself holds is a secret of that file.
    config.holds_secrets = secrets::in_file(own);
    config.server_properties = Some(ServerProperties {
        path: path.to_owned(),
        applied,
        hidden,
        notes,
        secret,
        text,
    });
    Ok(config)
}

/// Names the property and its file when a refused value came from it.
fn name_property(error: ConfigError, given: &[(String, &'static str)], path: &Path) -> ConfigError {
    let ConfigError::Value { key, reason } = error else {
        return error;
    };
    match given.iter().find(|(given, _)| given == key) {
        Some((_, property)) => ConfigError::Property {
            property,
            path: path.to_owned(),
            reason,
        },
        None => ConfigError::Value { key, reason },
    }
}
