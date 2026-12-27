//! The `[replay]` table: recording the ticks for a deterministic replay
//! ([ADR-0053](../../../docs/adr/ADR-0053-the-replay-file-format.md)).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// The `[replay]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct ReplayFile {
    /// Record the inputs and output digests of every tick.
    pub record: bool,
    /// The recording. `--record <file>` on the command line sets it and turns recording on.
    pub path: String,
    /// Keep the outputs of each tick as text, not only their digest.
    pub full_outputs: bool,
}

impl Default for ReplayFile {
    fn default() -> Self {
        Self {
            record: false,
            path: "replays/orewyn.orewynrpl".to_owned(),
            full_outputs: false,
        }
    }
}

/// The replay settings, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaySettings {
    /// Whether the instance records.
    pub record: bool,
    /// The recording.
    pub path: PathBuf,
    /// Whether the records keep the outputs as text.
    pub full_outputs: bool,
}

impl Default for ReplaySettings {
    fn default() -> Self {
        settings(ReplayFile::default())
    }
}

pub(crate) fn settings(f: ReplayFile) -> ReplaySettings {
    ReplaySettings {
        record: f.record,
        path: PathBuf::from(f.path),
        full_outputs: f.full_outputs,
    }
}
