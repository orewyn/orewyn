//! `mode = "service"`: the instance that keeps the data a cluster shares, and
//! the link a game instance holds to it
//! ([ADR i0274](../../../../docs/adr/i0274-service-instance-and-its-storage.md)).

mod backup;
mod client;
pub(super) mod messages;
mod sqlite;
mod storage;

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::Context as _;
use tokio::sync::watch;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use backup::back_up_service;
pub(in crate::instance) use client::{ServiceEnd, ServiceLink};
pub(super) use sqlite::open_database;
pub use storage::{Claim, ServiceStorage, WriteId, open_service_storage};

use super::identity;
use super::protocol::VERSION;
use super::protocol::{CLAIMS, WRITES, decode, encode};
use crate::config::{Cluster, Config};
use crate::net::link::{Incoming, Limits, Link, Listener, Role};
use messages::{FromService, ToService};

/// The wait after a failed accept, such as when no file handle is free.
const ACCEPT_RETRY: Duration = Duration::from_millis(100);

/// How long a game instance that is not linked keeps its keys, from the end of
/// its last link or the start of the service: it may hold writes that have not
/// arrived. More than a dial that hangs and the longest wait between two dials.
const RELINK: Duration = Duration::from_secs(25);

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
}

impl Held {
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
    match serve(link, &game, &held).await {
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
    });
}

/// Answers one game instance, one message at a time and in their order: a
/// claim sees the writes that were sent before it. A message that the storage
/// fails on ends the link, so that a write is sent again.
async fn serve(link: Link, game: &str, held: &Held) -> anyhow::Result<()> {
    let version = link.version();
    let (sender, mut receiver) = link.split();
    while let Some(message) = receiver.recv().await? {
        anyhow::ensure!(version >= WRITES, "unknown message");
        let answer = match decode(&message)? {
            ToService::Write {
                stream,
                seq,
                oldest,
                key,
                epoch,
                value,
            } => {
                // Under the name of the certificate, so that the copy of an
                // outbox file on another instance is a writer of its own.
                let writer = format!("{game}/{stream}");
                let id = WriteId {
                    writer: &writer,
                    seq,
                    oldest,
                };
                let written = if value.is_empty() {
                    held.storage.release(id, &key, epoch).await?
                } else {
                    held.storage.put(id, &key, epoch, &value).await?
                };
                FromService::Written { seq, written }
            }
            ToService::Claim { id, key } => {
                anyhow::ensure!(version >= CLAIMS, "unknown message");
                let gone = |holder: &str| held.gone(holder);
                let claim = held.storage.claim(&key, game, &gone).await?;
                FromService::Claimed { id, claim }
            }
        };
        sender.send(encode(&answer)?).await?;
    }
    Ok(())
}
