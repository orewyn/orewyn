//! The `[forwarding]` table: whether a proxy sends the players
//! ([ADR-0122](../../../docs/adr/ADR-0122-accepting-forwarding-in-a-standalone-instance.md)).
//! The secret itself is not part of the config; the instance reads it.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::plugins::bad;
use crate::config::settings::{Config, ConfigError, Mode};

/// The values of `forwarding.mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ForwardingMode {
    /// Players connect directly.
    #[default]
    None,
    /// Velocity's modern forwarding.
    Velocity,
}

/// The `[forwarding]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct ForwardingFile {
    /// Who may send players.
    pub mode: ForwardingMode,
    /// The file with the shared secret.
    pub secret_file: String,
}

impl Default for ForwardingFile {
    fn default() -> Self {
        Self {
            mode: ForwardingMode::None,
            secret_file: "forwarding.secret".to_owned(),
        }
    }
}

/// Where players come from, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Forwarding {
    /// Players connect directly.
    None,
    /// Only a Velocity proxy that knows the secret sends players.
    Velocity {
        /// Read when the environment has no secret.
        secret_file: PathBuf,
    },
}

pub(crate) fn settings(f: ForwardingFile) -> Result<Forwarding, ConfigError> {
    Ok(match f.mode {
        ForwardingMode::None => Forwarding::None,
        ForwardingMode::Velocity if f.secret_file.is_empty() => {
            return Err(bad("forwarding.secret-file", "must name a file"));
        }
        ForwardingMode::Velocity => Forwarding::Velocity {
            secret_file: PathBuf::from(f.secret_file),
        },
    })
}

impl Config {
    /// Whether players join without an account: offline mode with no proxy that
    /// checks them. `online-mode` has no effect behind a proxy.
    #[must_use]
    pub fn offline_mode(&self) -> bool {
        self.mode == Mode::Offline && self.forwarding == Forwarding::None
    }
}
