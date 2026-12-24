//! The `[log]` table: how much the instance logs and the files it keeps
//! ([ADR i0428](../../docs/adr/i0428-log-files-that-rotate.md)).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::Key;
use crate::config::plugins::bad;
use crate::config::settings::ConfigError;

/// The `[log]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct LogFile {
    /// `off`, `error`, `warn`, `info`, `debug` or `trace`.
    pub level: String,
    /// Directory of the log files; empty writes none.
    pub dir: String,
    /// KiB at which the current file is rotated.
    pub max_size_kib: u32,
    /// Most rotated files that are kept.
    pub max_files: u32,
    /// Show the addresses of players.
    pub player_addresses: bool,
}

impl Default for LogFile {
    fn default() -> Self {
        Self {
            level: "info".to_owned(),
            dir: "logs".to_owned(),
            max_size_kib: 10 * 1024,
            max_files: 30,
            player_addresses: false,
        }
    }
}

/// The least severe lines that are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogLevel {
    /// Nothing.
    Off,
    /// Errors.
    Error,
    /// And warnings.
    Warn,
    /// And what the instance does.
    #[default]
    Info,
    /// And detail for a fault report.
    Debug,
    /// Everything.
    Trace,
}

impl LogLevel {
    pub(crate) fn parse(key: &'static str, name: &str) -> Result<Self, ConfigError> {
        Ok(match name {
            "off" => Self::Off,
            "error" => Self::Error,
            "warn" => Self::Warn,
            "info" => Self::Info,
            "debug" => Self::Debug,
            "trace" => Self::Trace,
            other => {
                let why = format!("`{other}` is not off, error, warn, info, debug or trace");
                return Err(bad(key, &why));
            }
        })
    }
}

/// The log settings, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogSettings {
    /// The level of the instance.
    pub level: LogLevel,
    /// Directory of the log files, if any are written.
    pub dir: Option<PathBuf>,
    /// Bytes at which the current file is rotated.
    pub max_size: u64,
    /// Most rotated files that are kept.
    pub max_files: usize,
    /// Whether lines keep player addresses.
    pub player_addresses: bool,
}

impl Default for LogSettings {
    /// Standard output only, for tools that run without a config.
    fn default() -> Self {
        Self {
            level: LogLevel::Info,
            dir: None,
            max_size: 0,
            max_files: 0,
            player_addresses: false,
        }
    }
}

pub(crate) fn settings(f: LogFile) -> Result<LogSettings, ConfigError> {
    if f.max_size_kib == 0 {
        return Err(bad("log.max-size-kib", "must be at least 1"));
    }
    Ok(LogSettings {
        level: LogLevel::parse("log.level", &f.level)?,
        dir: (!f.dir.is_empty()).then(|| PathBuf::from(f.dir)),
        max_size: u64::from(f.max_size_kib) * 1024,
        max_files: usize::try_from(f.max_files).unwrap_or(usize::MAX),
        player_addresses: f.player_addresses,
    })
}

/// The keys of the table.
pub(crate) const KEYS: &[Key] = &[
    Key {
        name: "log.level",
        doc: "The least severe lines that are logged: `off`, `error`, `warn`, `info`, `debug` or `trace`. The `RUST_LOG` variable, such as `info,orewyn::net=debug`, wins over it. `log-level` in the table of a plugin sets the level of that plugin. Read at start.",
    },
    Key {
        name: "log.dir",
        doc: "Directory of the log files: `latest.log` and the rotated `YYYY-MM-DD-N.log` (UTC). Empty writes to standard output only. Two instances need two directories. Read at start.",
    },
    Key {
        name: "log.max-size-kib",
        doc: "`latest.log` is rotated before it grows over this many KiB, and also when the day changes. At least 1.",
    },
    Key {
        name: "log.max-files",
        doc: "Most rotated files that are kept; the oldest are deleted. Only files named like a rotated log are touched.",
    },
    Key {
        name: "log.player-addresses",
        doc: "Show the IP addresses of players in the log, on standard output and in the files. Secrets stay hidden, and crash reports never show addresses.",
    },
];
