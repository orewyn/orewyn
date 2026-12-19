//! What every connection shares.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use tokio_util::sync::CancellationToken;

/// The edge's settings, mapped from the config by the instance.
#[derive(Debug, Clone)]
pub struct EdgeSettings {
    /// The server list message.
    pub motd: String,
    /// The server list icon as a `data:image/png;base64,...` URL.
    pub favicon: Option<String>,
    /// The player count shown as the maximum.
    pub max_players: u32,
    /// How long the edge waits for each packet before play.
    pub handshake_timeout: Duration,
}

/// State shared by all connections of an instance.
#[derive(Debug)]
pub struct EdgeContext {
    /// The settings.
    pub settings: EdgeSettings,
    /// Players in the play state.
    online: AtomicU32,
    /// Cancelled when the instance shuts down.
    pub shutdown: CancellationToken,
}

impl EdgeContext {
    /// A context with no players online.
    #[must_use]
    pub fn new(settings: EdgeSettings, shutdown: CancellationToken) -> Self {
        Self {
            settings,
            online: AtomicU32::new(0),
            shutdown,
        }
    }

    /// Players in the play state now.
    #[must_use]
    pub fn online(&self) -> u32 {
        self.online.load(Ordering::Relaxed)
    }
}
