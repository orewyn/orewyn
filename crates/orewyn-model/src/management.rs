//! What the management protocol asks the kernel. Each call is an input of a
//! tick, so a replay needs no network.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// One call of a management client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ManagementCall {
    /// Who is online.
    Status,
}

/// A player that the management protocol names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ManagedPlayer {
    /// The UUID.
    pub id: Uuid,
    /// The name.
    pub name: String,
}

/// What the kernel answers to a [`ManagementCall`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManagementReply {
    /// The players online, by name.
    Status(Vec<ManagedPlayer>),
}
