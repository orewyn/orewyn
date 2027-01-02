//! What an instance tells the clients of the management protocol.

use std::net::IpAddr;

use serde::Serialize;

use crate::model::operations::RunProgress;

use super::{BanRecord, IpBanRecord, ManagedPlayer, OperatorRecord, RuleState};

/// Something that happened, for the clients of the management protocol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// The instance has started.
    Started,
    /// The instance stops.
    Stopping,
    /// The worlds and players are being saved.
    Saving,
    /// The save ended.
    Saved,
    /// A player tried to log in. Not sent to clients: it makes [`Notice::Activity`].
    LoginAttempt,
    /// Something happened on the instance; at most one every 30 seconds.
    Activity,
    /// The heartbeat interval has passed: each client is sent the status.
    Heartbeat,
    /// A player entered play.
    Joined(ManagedPlayer),
    /// A player left.
    Left(ManagedPlayer),
    /// Put on the whitelist.
    Allowed(ManagedPlayer),
    /// Taken off the whitelist.
    Disallowed(ManagedPlayer),
    /// Made an operator, or changed.
    Opped(OperatorRecord),
    /// No operator any more.
    Deopped(OperatorRecord),
    /// Banned.
    Banned(BanRecord),
    /// The ban of a player was lifted.
    Pardoned(ManagedPlayer),
    /// An address was banned.
    IpBanned(IpBanRecord),
    /// The ban of an address was lifted.
    IpPardoned(IpAddr),
    /// A game rule of the default world changed.
    RuleChanged(RuleState),
    /// A game rule changed in the worlds of one save.
    WorldRuleChanged {
        /// The loaded worlds that share the rule, by ID.
        worlds: Vec<String>,
        /// The rule as it is now.
        rule: RuleState,
    },
    /// A backup started.
    BackupStarted,
    /// A backup ended: its name, or why it failed.
    BackupEnded(Result<String, String>),
    /// Plugins were turned on or off, reloaded or paused, or a reload was refused.
    Plugins {
        /// Each of them as it is now.
        plugins: Vec<PluginStatus>,
        /// Why a reload was refused; `None` for a change.
        refused: Option<String>,
    },
    /// A pre-generation run has done more chunks, or was paused by the instance.
    Pregenerating(RunProgress),
    /// A pre-generation run is over.
    Pregenerated {
        /// Where it ended.
        run: RunProgress,
        /// Whether someone cancelled it rather than it doing every chunk.
        cancelled: bool,
    },
}

/// Whether a plugin runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginState {
    /// It runs.
    On,
    /// It does not run: turned off, not approved, or it did not load.
    Off,
    /// It runs, and no call reaches it for now because it kept trapping.
    Paused,
}

/// One plugin of the instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PluginStatus {
    /// The plugin ID.
    pub id: String,
    /// The version of its package.
    pub version: String,
    /// Whether it runs.
    pub state: PluginState,
    /// Why it does not run; `None` while it is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The permissions that it asks for and the config does not approve.
    pub permissions: Vec<String>,
}
