//! Why a config file is refused.

use std::path::PathBuf;

/// Why the config could not be read.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// The file could not be read.
    #[error("could not read {path}: {source}")]
    Read {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// A new file with the defaults could not be written.
    #[error("could not create {path}: {source}")]
    Write {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// The file is not valid TOML or has an unknown key.
    /// By line and column, without the line's text: it can hold a secret.
    #[error("invalid config: {0}")]
    Parse(String),
    /// A value of `server.properties` is not allowed.
    #[error("invalid value of `{property}` in {path}: {reason}")]
    Property {
        /// The property.
        property: &'static str,
        /// The file.
        path: PathBuf,
        /// Why.
        reason: String,
    },
    /// A value is not allowed.
    #[error("invalid value for `{key}`: {reason}")]
    Value {
        /// The key.
        key: &'static str,
        /// Why.
        reason: String,
    },
}

impl ConfigError {
    /// Why `text` is no config. There is no `From`: the error of `toml` quotes the line.
    pub(crate) fn parse(error: &toml::de::Error, text: &str) -> Self {
        Self::Parse(crate::toml_error::told_de(error, text))
    }
}
