//! The answers of the kernel to a management call.

use std::sync::Arc;

use super::{
    BanRecord, IpBanRecord, ManagedPlayer, OperatorRecord, PlayerRef, RuleState, WorldStatus,
};
use crate::model::Setting;
use crate::model::operations::{Backups, Profile};

/// What the kernel answers to a [`ManagementCall`](super::ManagementCall).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManagementReply {
    /// Players, by name: those online, or the whitelist.
    Players(Vec<ManagedPlayer>),
    /// The players that were kicked, as the call named them.
    Kicked(Vec<PlayerRef>),
    /// The operators, by name.
    Operators(Vec<OperatorRecord>),
    /// The banned players, by name.
    Bans(Vec<BanRecord>),
    /// The banned addresses.
    IpBans(Vec<IpBanRecord>),
    /// Whether the call did all it was asked.
    Done(bool),
    /// Game rules: all of them, or the one that a call changed.
    Rules(Vec<RuleState>),
    /// The loaded worlds, by ID.
    Worlds(Vec<WorldStatus>),
    /// A setting with its value.
    Setting(Setting),
    /// The difficulty of the default world.
    Difficulty(crate::model::Difficulty),
    /// The backups.
    Backups(Backups),
    /// The pre-generation runs, by world.
    Pregeneration(Vec<crate::model::operations::RunProgress>),
    /// Whether the plugin profiler runs.
    Profiling(bool),
    /// The report of the profiler run that a call stopped.
    Profile(Arc<Profile>),
    /// The call was refused, with why.
    Refused(String),
}
