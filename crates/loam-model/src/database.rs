//! The answer of the database on its way to a plugin.

use std::sync::mpsc::TrySendError;

use crate::link::{EdgeEvent, EdgeLink};

/// The answer to one `host:database` request, on its way to the copy that asked.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct DatabaseReply {
    /// The plugin ID.
    pub plugin: String,
    /// The world of the copy; empty at instance scope.
    pub world: String,
    /// The region key of the copy; 0 below region scope.
    pub region: u64,
    /// The number that the request got.
    pub ticket: u64,
    /// The reply in the form of `loam_world::db`.
    pub bytes: Vec<u8>,
}

impl EdgeLink {
    /// Gives the kernel the answer of the database.
    ///
    /// # Errors
    ///
    /// The reply, when the queue is full: the caller tries again, because a
    /// plugin waits for it.
    pub fn database(&self, reply: Box<DatabaseReply>) -> Result<(), Box<DatabaseReply>> {
        match self.presence.try_send(EdgeEvent::Database(reply)) {
            Err(TrySendError::Full(EdgeEvent::Database(reply))) => Err(reply),
            _ => Ok(()),
        }
    }
}
