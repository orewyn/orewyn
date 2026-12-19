//! What every connection shares.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use loam_auth::session::SessionService;
use loam_protocol::Uuid;
use tokio_util::sync::CancellationToken;

use crate::error::EdgeError;
use crate::registries::{RegistrySync, SyncPackets};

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
    /// Compress packets of at least this many bytes; `None` for no compression.
    pub compression: Option<u32>,
    /// Accept clients that arrive by a transfer.
    pub allow_transfers: bool,
}

/// How players are checked.
pub enum Auth {
    /// Key exchange, encryption and the session check.
    Online(Arc<SessionService>),
    /// No check: offline IDs and no encryption. For development only.
    Offline,
}

impl std::fmt::Debug for Auth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Online(_) => "Online",
            Self::Offline => "Offline",
        })
    }
}

/// State shared by all connections of an instance.
#[derive(Debug)]
pub struct EdgeContext {
    /// The settings.
    pub settings: EdgeSettings,
    /// How players are checked.
    pub auth: Auth,
    /// This instance's session ID, sent at the end of login.
    pub session_id: Uuid,
    /// The registry and tag packets of the configuration state.
    pub(crate) sync: SyncPackets,
    /// Players in the play state.
    online: AtomicU32,
    /// Cancelled when the instance shuts down.
    pub shutdown: CancellationToken,
}

impl EdgeContext {
    /// A context with no players online.
    ///
    /// # Errors
    ///
    /// Fails if the registry data has a name that is not an identifier.
    pub fn new(
        settings: EdgeSettings,
        auth: Auth,
        session_id: Uuid,
        registries: &RegistrySync,
        shutdown: CancellationToken,
    ) -> Result<Self, EdgeError> {
        Ok(Self {
            settings,
            auth,
            session_id,
            sync: SyncPackets::build(registries)?,
            online: AtomicU32::new(0),
            shutdown,
        })
    }

    /// Players in the play state now.
    #[must_use]
    pub fn online(&self) -> u32 {
        self.online.load(Ordering::Relaxed)
    }
}
