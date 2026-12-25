//! `mode = "service"`: the instance that keeps the data a cluster shares, and
//! the link a game instance holds to it
//! ([ADR i0274](../../../../docs/adr/i0274-service-instance-and-its-storage.md)).

mod backup;
mod client;
mod link;
pub(super) mod messages;
mod peers;
mod providers;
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

use super::{identity, versions_of};
use crate::config::{Cluster, Config};
use crate::net::link::{Incoming, Limits, Listener, Role};
use crate::plugin::host::{Host, LoadReport};
use peers::Peers;
use providers::Calls;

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

/// The names of the linked game instances, one entry for each link.
type Linked = watch::Sender<Vec<String>>;

/// A running service instance.
pub struct Service {
    addr: SocketAddr,
    storage: Arc<dyn ServiceStorage>,
    /// The providers of the cluster-scope contracts.
    host: Host,
    linked: watch::Receiver<Vec<String>>,
    shutdown: CancellationToken,
    tasks: TaskTracker,
}

impl Service {
    /// Loads the certificate and the plugins of the role `service`, opens the
    /// storage and listens for the game instances.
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
        let shutdown = CancellationToken::new();
        let tasks = TaskTracker::new();
        let (host, calls) = providers::start(config, &tasks)?;
        let listener = Listener::bind(
            *listen,
            &identity,
            &[Role::Game],
            versions_of(member),
            Limits::default(),
        )
        .await
        .with_context(|| format!("binding {listen}"))?;
        let addr = listener.local_addr()?;
        tracing::info!(
            server.address = %addr.ip(),
            server.port = addr.port(),
            "listening for game instances"
        );
        let (set, linked) = watch::channel(Vec::new());
        let held = Held {
            linked: set,
            storage: Arc::clone(&storage),
            started: Instant::now(),
            lost: Arc::default(),
            changed: broadcast::channel(CHANGES).0,
            calls,
            wanted: broadcast::channel(WANTED).0,
            peers: Peers::new(),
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
            host,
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

    /// Which plugins provide contracts here, and which are off.
    #[must_use]
    pub fn load_report(&self) -> &LoadReport {
        self.host.report()
    }

    /// Ends every link, stops the plugins and closes the storage.
    pub async fn shutdown(self) {
        tracing::info!("shutting down");
        self.shutdown.cancel();
        self.tasks.close();
        self.tasks.wait().await;
        crate::instance::running::off_the_runtime(|| self.host.shutdown());
        if let Err(e) = self.storage.close().await {
            tracing::warn!(
                exception.message = %format_args!("{e:#}"),
                "closing the storage failed"
            );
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
    calls: Calls,
    /// The holder and key of each claim of a joining player that is held.
    wanted: broadcast::Sender<(String, String)>,
    /// Chat and private messages between the game instances.
    peers: Peers,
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
                tracing::warn!(exception.message = %e, "accepting a link failed");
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
        Err(e) => {
            return tracing::debug!(network.peer.address = %address.ip(), network.peer.port = address.port(), exception.message = %e, "link refused");
        }
    };
    let game = link.peer().name.to_string();
    tracing::info!(service.peer.name = %game, "game instance linked");
    held.linked.send_modify(|linked| linked.push(game.clone()));
    match link::serve(link, &game, &held).await {
        Ok(()) => tracing::info!(service.peer.name = %game, "game instance unlinked"),
        Err(e) => {
            tracing::warn!(
                service.peer.name = %game,
                exception.message = %format_args!("{e:#}"),
                "link lost"
            );
        }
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
            held.peers.gone(&game);
        }
    });
}
