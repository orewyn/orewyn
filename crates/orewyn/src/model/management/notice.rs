//! What an instance tells the clients of the management protocol.

use std::net::IpAddr;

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
}
