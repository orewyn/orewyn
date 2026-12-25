//! `mode = "service"`: the instance that keeps the data a cluster shares, and
//! the link a game instance holds to it
//! ([ADR i0274](../../../../docs/adr/i0274-service-instance-and-its-storage.md)).

mod backup;
mod client;
mod link;
pub(super) mod messages;
mod sqlite;
mod storage;

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::Context as _;
use tokio::sync::{broadcast, watch};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use backup::back_up_service;
pub(in crate::instance) use client::{ServiceEnd, ServiceLink};
pub(super) use sqlite::open_database;
pub use storage::{Claim, ServiceStorage, WriteId, open_service_storage};

use super::identity;
use super::protocol::VERSION;
use crate::config::{Cluster, Config};
use crate::model::Whisper;
use crate::net::link::{Incoming, Limits, Listener, Role};
use messages::FromService;

/// The wait after a failed accept, such as when no file handle is free.
const ACCEPT_RETRY: Duration = Duration::from_millis(100);

/// How long a game instance that is not linked keeps its keys, from the end of
/// its last link or the start of the service: it may hold writes that have not
/// arrived. More than a dial that hangs and the longest wait between two dials.
const RELINK: Duration = Duration::from_secs(25);

/// The changed keys that a link can fall behind by before it starts again.
const CHANGES: usize = 1024;

/// The players wanted elsewhere that a link can fall behind by. One that is
/// left out is asked for again with the next claim.
const WANTED: usize = 256;

/// The chat lines and private messages that a link can fall behind by before it misses some.
const CHAT: usize = 256;

/// The names of the linked game instances, one entry for each link.
type Linked = watch::Sender<Vec<String>>;

/// A running service instance.
pub struct Service {
    addr: SocketAddr,
    storage: Arc<dyn ServiceStorage>,
    linked: watch::Receiver<Vec<String>>,
    shutdown: CancellationToken,
    tasks: TaskTracker,
}

impl Service {
    /// Loads the certificate, opens the storage and listens for the game instances.
    ///
    /// # Errors
    ///
    /// Fails if the config is not for a service instance, the certificate or
    /// the storage cannot be used, or the port is taken.
    pub async fn start(config: &Config) -> anyhow::Result<Self> {
        let Cluster::Service { member, listen } = &config.cluster else {
            anyhow::bail!("`mode` is not \"service\"");
        };
        let identity = identity(member, Role::Service)?;
        // Opened before the port, so that a game instance never links to a
        // service that cannot keep its data.
        let storage = open_service_storage(&config.service).await?;
        let listener = Listener::bind(
            *listen,
            &identity,
            &[Role::Game],
            VERSION,
            Limits::default(),
        )
        .await
        .with_context(|| format!("binding {listen}"))?;
        let addr = listener.local_addr()?;
        tracing::info!(%addr, "listening for game instances");
        let (set, linked) = watch::channel(Vec::new());
        let shutdown = CancellationToken::new();
        let tasks = TaskTracker::new();
        let held = Held {
            linked: set,
            storage: Arc::clone(&storage),
            started: Instant::now(),
            lost: Arc::default(),
            changed: broadcast::channel(CHANGES).0,
            wanted: broadcast::channel(WANTED).0,
            chat: broadcast::channel(CHAT).0,
            online: Arc::default(),
        };
        tasks.spawn(accept(listener, held, shutdown.clone(), tasks.clone()));
        if config.backup.interval > 0 {
            tasks.spawn(back_up_service(
                config.backup.clone(),
                config.service.path.clone(),
                shutdown.clone(),
            ));
        }
        Ok(Self {
            addr,
            storage,
            linked,
            shutdown,
            tasks,
        })
    }

    /// The bound link port.
    #[must_use]
    pub const fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// The names of the game instances that are linked now, and every change.
    #[must_use]
    pub fn linked(&self) -> watch::Receiver<Vec<String>> {
        self.linked.clone()
    }

    /// Ends every link and closes the storage.
    pub async fn shutdown(self) {
        tracing::info!("shutting down");
        self.shutdown.cancel();
        self.tasks.close();
        self.tasks.wait().await;
        if let Err(e) = self.storage.close().await {
            tracing::warn!("closing the storage failed: {e:#}");
        }
    }
}

/// What each link needs.
#[derive(Clone)]
struct Held {
    linked: Linked,
    storage: Arc<dyn ServiceStorage>,
    started: Instant,
    /// When each game instance lost a link.
    lost: Arc<Mutex<BTreeMap<String, Instant>>>,
    /// The shared keys that were written, for every link.
    changed: broadcast::Sender<String>,
    /// The holder and key of each claim of a joining player that is held.
    wanted: broadcast::Sender<(String, String)>,
    /// The chat lines and private messages, for every link.
    chat: broadcast::Sender<(To, FromService)>,
    /// The names of the players of each linked game instance.
    online: Arc<Mutex<BTreeMap<String, Vec<String>>>>,
}

/// Which game instances a message of [`Held::chat`] is for.
#[derive(Clone)]
enum To {
    /// Every one but the one that said it.
    AllBut(String),
    Only(String),
}

impl To {
    fn includes(&self, game: &str) -> bool {
        match self {
            Self::AllBut(sender) => sender != game,
            Self::Only(target) => target == game,
        }
    }
}

impl Held {
    fn online(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Vec<String>>> {
        self.online.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Passes a private message on to the game instance that has its player,
    /// other than `from`, under the name that the player has there.
    fn whisper(&self, from: &str, mut whisper: Whisper) -> FromService {
        let found = self
            .online()
            .iter()
            .filter(|(game, _)| *game != from)
            .find_map(|(game, names)| {
                let name = names.iter().find(|n| n.eq_ignore_ascii_case(&whisper.to))?;
                Some((game.clone(), name.clone()))
            });
        let Some((game, name)) = found else {
            let found = false;
            return FromService::Whispered { whisper, found };
        };
        whisper.to = name;
        // A link that just ended: the message is lost with it.
        let message = FromService::Whisper(whisper.clone());
        let found = self.chat.send((To::Only(game), message)).is_ok();
        FromService::Whispered { whisper, found }
    }

    /// Whether the hold of `game` may be taken over.
    fn gone(&self, game: &str) -> bool {
        let lost = self.lost.lock().unwrap_or_else(PoisonError::into_inner);
        let since = lost.get(game).unwrap_or(&self.started);
        since.elapsed() >= RELINK && !self.linked.borrow().iter().any(|name| name == game)
    }
}

async fn accept(listener: Listener, held: Held, stop: CancellationToken, tasks: TaskTracker) {
    loop {
        let incoming = tokio::select! {
            () = stop.cancelled() => break,
            incoming = listener.accept() => incoming,
        };
        match incoming {
            Ok(incoming) => {
                let (held, stop) = (held.clone(), stop.clone());
                tasks.spawn(async move {
                    stop.run_until_cancelled(hold(incoming, held)).await;
                });
            }
            Err(e) => {
                tracing::warn!("accepting a link failed: {e}");
                tokio::time::sleep(ACCEPT_RETRY).await;
            }
        }
    }
}

/// Holds one link until the game instance ends it.
async fn hold(incoming: Incoming, held: Held) {
    let address = incoming.address();
    let link = match incoming.handshake().await {
        Ok(link) => link,
        // Debug: anyone who reaches the port can cause this as often as they like.
        Err(e) => return tracing::debug!(%address, "link refused: {e}"),
    };
    let game = link.peer().name.to_string();
    tracing::info!(%game, "game instance linked");
    held.linked.send_modify(|linked| linked.push(game.clone()));
    match link::serve(link, &game, &held).await {
        Ok(()) => tracing::info!(%game, "game instance unlinked"),
        Err(e) => tracing::warn!(%game, "link lost: {e:#}"),
    }
    // Noted before the name goes, so that no claim sees it gone without a time.
    held.lost
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(game.clone(), Instant::now());
    held.linked.send_modify(|linked| {
        if let Some(at) = linked.iter().position(|name| *name == game) {
            linked.remove(at);
        }
        if !linked.contains(&game) {
            held.online().remove(&game);
        }
    });
}
