//! The `[events]` table: the event pipeline and the inspector.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::settings::ConfigError;

/// The `[events]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct EventsFile {
    /// Deepest chain of child events, and most generations of events raised in React for one tick.
    pub max_child_depth: u32,
    /// Plugin IDs that break ties inside one band; the first wins.
    pub rank: Vec<String>,
    /// The event inspector.
    pub inspector: InspectorFile,
}

impl Default for EventsFile {
    fn default() -> Self {
        Self {
            max_child_depth: 16,
            rank: Vec::new(),
            inspector: InspectorFile::default(),
        }
    }
}

/// The `[events.inspector]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct InspectorFile {
    /// Write the inspector file.
    pub enabled: bool,
    /// The file, as JSON lines.
    pub path: String,
    /// The file stops growing at this size, in MiB.
    pub max_mib: u64,
}

impl Default for InspectorFile {
    fn default() -> Self {
        Self {
            enabled: false,
            path: "logs/events.jsonl".to_owned(),
            max_mib: 64,
        }
    }
}

/// The event settings, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventSettings {
    /// See [`EventsFile::max_child_depth`].
    pub max_child_depth: u32,
    /// The rank list: plugin IDs, first wins.
    pub rank: Vec<String>,
    /// Whether the inspector file is written.
    pub inspector_enabled: bool,
    /// The inspector file.
    pub inspector_path: PathBuf,
    /// The size at which the inspector file stops growing, in MiB.
    pub inspector_max_mib: u64,
}

impl Default for EventSettings {
    fn default() -> Self {
        // The defaults of the file are valid; a test checks it.
        settings(EventsFile::default()).unwrap_or_else(|_| Self {
            max_child_depth: 16,
            rank: Vec::new(),
            inspector_enabled: false,
            inspector_path: PathBuf::from("logs/events.jsonl"),
            inspector_max_mib: 64,
        })
    }
}

pub(crate) fn settings(f: EventsFile) -> Result<EventSettings, ConfigError> {
    if f.max_child_depth == 0 || f.max_child_depth > 1024 {
        return Err(ConfigError::Value {
            key: "events.max-child-depth",
            reason: "must be 1 to 1024".to_owned(),
        });
    }
    if f.inspector.max_mib == 0 {
        return Err(ConfigError::Value {
            key: "events.inspector.max-mib",
            reason: "must be at least 1".to_owned(),
        });
    }
    Ok(EventSettings {
        max_child_depth: f.max_child_depth,
        rank: f.rank,
        inspector_enabled: f.inspector.enabled,
        inspector_path: PathBuf::from(f.inspector.path),
        inspector_max_mib: f.inspector.max_mib,
    })
}
