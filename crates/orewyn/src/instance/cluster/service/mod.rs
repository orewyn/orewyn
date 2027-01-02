//! `mode = "service"`: the instance that keeps the data a cluster shares, and
//! the link a game instance holds to it
//! ([ADR-0299](../../../../docs/adr/ADR-0299-service-instance-and-its-storage.md)).

mod accept;
mod backup;
mod claim;
mod client;
mod link;
pub(super) mod messages;
mod peers;
mod providers;
mod sqlite;
mod storage;

use crate::clock::{Clock, SystemClock};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use tokio::sync::{broadcast, watch};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use accept::accept;
use backup::back_up_service;
pub(in crate::instance) use client::{ServiceEnd, ServiceLink};
pub(super) use sqlite::open_database;
pub use storage::{Claim, ServiceStorage, WriteId, open_service_storage};

use super::{identity, versions_of};
use crate::config::{Cluster, Config};
use crate::instance::health::{Health, Probe};
use crate::instance::metrics::{self, Metrics};
use crate::net::link::{Limits, Listener, Role};
use crate::plugin::host::{Host, LoadReport};
use peers::Peers;
use providers::Calls;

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
    metrics: Metrics,
    health: Option<Health>,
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
        let health = Health::start(config, Arc::new(SystemClock))?;
        // Opened before the port, so that a game instance never links to a
        // service that cannot keep its data.
        let storage = open_service_storage(&config.service).await?;
        let shutdown = CancellationToken::new();
        let tasks = TaskTracker::new();
        let mut metrics = Metrics::prepare(config)?;
        let endpoint = metrics::bind(config).await?;
        let (host, calls) = providers::start(config, &metrics, &tasks)?;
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
        let links = linked.clone();
        metrics.of_links(move || links.borrow().len());
        metrics.serve(endpoint, &shutdown, &tasks);
        let clock = Arc::new(SystemClock);
        let held = Held {
            linked: set,
            storage: Arc::clone(&storage),
            started: clock.now(),
            clock,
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
        if let Some(health) = &health {
            let runtime = tokio::runtime::Handle::current();
            health.started(Probe::Storage(Arc::clone(&storage), runtime));
        }
        Ok(Self {
            health,
            addr,
            storage,
            host,
            linked,
            shutdown,
            tasks,
            metrics,
        })
    }

    /// The bound link port.
    #[must_use]
    pub const fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// The address of the metrics endpoint, when the config turns it on.
    #[must_use]
    pub const fn metrics_addr(&self) -> Option<SocketAddr> {
        self.metrics.address()
    }

    /// The address of the health listener, when the config turns it on.
    #[must_use]
    pub fn health_addr(&self) -> Option<SocketAddr> {
        self.health.as_ref().map(Health::address)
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
        if let Some(health) = &self.health {
            health.stopping();
        }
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
        self.metrics.shutdown().await;
        if let Some(health) = self.health {
            health.shutdown();
        }
    }
}

/// What each link needs.
#[derive(Clone)]
struct Held {
    linked: Linked,
    storage: Arc<dyn ServiceStorage>,
    clock: Arc<dyn Clock>,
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
        self.clock.since(*since) >= RELINK && !self.linked.borrow().iter().any(|name| name == game)
    }
}
