//! The `[service]` table: the storage of a service instance
//! ([ADR i0274](../../docs/adr/i0274-service-instance-and-its-storage.md)).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::Key;
use crate::config::settings::{ConfigError, value};

/// The `[service]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct ServiceFile {
    /// The provider of `orewyn:service-storage`.
    pub storage: String,
    /// Where the provider keeps its data.
    pub path: String,
}

impl Default for ServiceFile {
    fn default() -> Self {
        Self {
            storage: "sqlite:storage".to_owned(),
            path: "service.db".to_owned(),
        }
    }
}

/// The storage of a service instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceSettings {
    /// The provider ID.
    pub storage: String,
    /// Where the provider keeps its data.
    pub path: PathBuf,
}

pub(crate) fn settings(f: ServiceFile) -> Result<ServiceSettings, ConfigError> {
    if f.path.is_empty() {
        return Err(value("service.path", "names a file"));
    }
    Ok(ServiceSettings {
        storage: f.storage,
        path: PathBuf::from(f.path),
    })
}

/// The keys of the table, a group of [`crate::config::KEYS`].
pub(crate) const KEYS: &[Key] = &[
    Key {
        name: "service.storage",
        doc: "The storage of a service instance, a provider of `orewyn:service-storage`. `sqlite:storage`, one SQLite database file, is the only one.",
    },
    Key {
        name: "service.path",
        doc: "The database file of the service instance. It is created when missing. Keep it on a local disk, not a network share.",
    },
];
