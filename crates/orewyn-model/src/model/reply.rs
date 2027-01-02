//! The answer of a host service that does not answer in the call: the database, the
//! structure search, the renderer, the job pool, the profile service, HTTP requests and cluster calls.

use std::sync::mpsc::TrySendError;

use crate::model::link::{EdgeEvent, EdgeLink};

/// The answer to one request, on its way to the copy that asked.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct HostReply {
    /// The plugin ID.
    pub plugin: String,
    /// The number that the request got.
    pub ticket: u64,
    /// The reply in the form of the service: `orewyn_shared::world::db`,
    /// `orewyn_shared::world::structures`, `orewyn_shared::world::images` (also the result of a job) or
    /// `orewyn_shared::world::profiles` (also `orewyn_shared::world::cluster` for a cluster call).
    pub bytes: Vec<u8>,
}

impl EdgeLink {
    /// Gives the kernel the answer of the database.
    ///
    /// # Errors
    ///
    /// The reply, when the queue is full: the caller tries again, because a
    /// plugin waits for it.
    pub fn database(&self, reply: Box<HostReply>) -> Result<(), Box<HostReply>> {
        self.send_reply(EdgeEvent::Database(reply))
    }

    /// Gives the kernel the answer of a structure search.
    ///
    /// # Errors
    ///
    /// As [`EdgeLink::database`].
    pub fn located(&self, reply: Box<HostReply>) -> Result<(), Box<HostReply>> {
        self.send_reply(EdgeEvent::Located(reply))
    }

    /// Gives the kernel the nearest biome or point of interest that a search found.
    ///
    /// # Errors
    ///
    /// As [`EdgeLink::database`].
    pub fn nearest(&self, reply: Box<HostReply>) -> Result<(), Box<HostReply>> {
        self.send_reply(EdgeEvent::Nearest(reply))
    }

    /// Gives the kernel the biomes that a generator puts at positions.
    ///
    /// # Errors
    ///
    /// As [`EdgeLink::database`].
    pub fn biomes(&self, reply: Box<HostReply>) -> Result<(), Box<HostReply>> {
        self.send_reply(EdgeEvent::Biomes(reply))
    }

    /// Gives the kernel a rendered picture.
    ///
    /// # Errors
    ///
    /// As [`EdgeLink::database`].
    pub fn rendered(&self, reply: Box<HostReply>) -> Result<(), Box<HostReply>> {
        self.send_reply(EdgeEvent::Rendered(reply))
    }

    /// Gives the kernel the result of a job.
    ///
    /// # Errors
    ///
    /// As [`EdgeLink::database`].
    pub fn computed(&self, reply: Box<HostReply>) -> Result<(), Box<HostReply>> {
        self.send_reply(EdgeEvent::Computed(reply))
    }

    /// Gives the kernel the answer of a cluster call.
    ///
    /// # Errors
    ///
    /// As [`EdgeLink::database`].
    pub fn called(&self, reply: Box<HostReply>) -> Result<(), Box<HostReply>> {
        self.send_reply(EdgeEvent::Cluster(reply))
    }

    /// Gives the kernel a looked up profile.
    ///
    /// # Errors
    ///
    /// As [`EdgeLink::database`].
    pub fn profiled(&self, reply: Box<HostReply>) -> Result<(), Box<HostReply>> {
        self.send_reply(EdgeEvent::Profiled(reply))
    }

    /// Gives the kernel what came of a call on the data of a player who is away; only a
    /// replay does, as the kernel otherwise hears of it itself.
    ///
    /// # Errors
    ///
    /// As [`EdgeLink::database`].
    pub fn away_data(&self, reply: Box<HostReply>) -> Result<(), Box<HostReply>> {
        self.send_reply(EdgeEvent::AwayData(reply))
    }

    /// Gives the kernel what came of a plugin's HTTP request.
    ///
    /// # Errors
    ///
    /// As [`EdgeLink::database`].
    pub fn fetched(&self, reply: Box<HostReply>) -> Result<(), Box<HostReply>> {
        self.send_reply(EdgeEvent::Fetched(reply))
    }

    fn send_reply(&self, event: EdgeEvent) -> Result<(), Box<HostReply>> {
        match self.queue_event(event).map_err(|refused| *refused) {
            Err(TrySendError::Full(
                EdgeEvent::Database(reply)
                | EdgeEvent::Located(reply)
                | EdgeEvent::Nearest(reply)
                | EdgeEvent::Biomes(reply)
                | EdgeEvent::Rendered(reply)
                | EdgeEvent::Computed(reply)
                | EdgeEvent::Cluster(reply)
                | EdgeEvent::Profiled(reply)
                | EdgeEvent::AwayData(reply)
                | EdgeEvent::Fetched(reply),
            )) => Err(reply),
            _ => Ok(()),
        }
    }
}
