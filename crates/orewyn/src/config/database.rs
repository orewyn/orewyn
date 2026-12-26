//! The `[database]` table, and the `database` table of a plugin.

use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::settings::{ConfigError, value};

/// The `[database]` table as written.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct DatabaseFile {
    /// `sqlite:`, `mysql:`, `mariadb:` or `postgres:` URL.
    pub url: String,
    /// An environment variable that holds the URL, so the file holds no password.
    pub url_env: String,
    /// Connections for each schema.
    pub max_connections: u32,
    /// Milliseconds one request may take.
    pub timeout_ms: u64,
}

impl Default for DatabaseFile {
    fn default() -> Self {
        Self {
            url: "sqlite:orewyn.db".to_owned(),
            url_env: String::new(),
            max_connections: 8,
            timeout_ms: 10_000,
        }
    }
}

/// The URL can hold a password, so `Debug` leaves it out.
impl fmt::Debug for DatabaseFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DatabaseFile")
            .field("url_env", &self.url_env)
            .field("max_connections", &self.max_connections)
            .field("timeout_ms", &self.timeout_ms)
            .finish_non_exhaustive()
    }
}

/// Where the tables of one plugin live.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NamespaceFile {
    /// Put before each table name.
    pub prefix: String,
    /// Put after each table name.
    pub suffix: String,
    /// A schema of the plugin's own; empty for the shared one.
    pub schema: String,
}

/// The database of the instance.
#[derive(Clone, PartialEq, Eq)]
pub struct DatabaseSettings {
    /// The URL, from the file or the environment.
    pub url: String,
    /// Connections for each schema.
    pub max_connections: u32,
    /// The longest one request may take.
    pub timeout: Duration,
}

impl fmt::Debug for DatabaseSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DatabaseSettings")
            .field("max_connections", &self.max_connections)
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

pub(crate) fn settings(
    f: DatabaseFile,
    env: impl Fn(&str) -> Option<String>,
) -> Result<DatabaseSettings, ConfigError> {
    let url = if f.url_env.is_empty() {
        f.url
    } else {
        env(&f.url_env).ok_or_else(|| {
            value(
                "database.url-env",
                format!("the variable `{}` is not set", f.url_env),
            )
        })?
    };
    if f.max_connections == 0 {
        return Err(value("database.max-connections", "at least 1"));
    }
    if f.timeout_ms == 0 {
        return Err(value("database.timeout-ms", "at least 1"));
    }
    Ok(DatabaseSettings {
        url,
        max_connections: f.max_connections,
        timeout: Duration::from_millis(f.timeout_ms),
    })
}
