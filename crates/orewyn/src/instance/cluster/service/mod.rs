//! `mode = "service"`: the instance that keeps the data a cluster shares, and
//! the link a game instance holds to it
//! ([ADR i0274](../../../../docs/adr/i0274-service-instance-and-its-storage.md)).

mod client;
pub(super) mod messages;
mod providers;
mod sqlite;
mod storage;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use tokio::sync::{Semaphore, mpsc, watch};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

pub(in crate::instance) use client::ServiceLink;
pub(super) use sqlite::open_database;
pub use storage::{ServiceStorage, WriteId, open_service_storage};

use super::identity;
use super::protocol::VERSION;
use super::protocol::{CALLS, OPEN_CALLS, WRITES, decode, encode};
use crate::config::{Cluster, Config};
use crate::net::link::{Incoming, Limits, Link, Listener, Role};
use crate::plugin::host::{Host, LoadReport, MAX_CALL_BYTES};
use messages::{FromService, ToService};
use providers::{Calls, Request};

/// The wait after a failed accept, such as when no file handle is free.
const ACCEPT_RETRY: Duration = Duration::from_millis(100);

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
            VERSION,
            Limits::default(),
        )
        .await
        .with_context(|| format!("binding {listen}"))?;
        let addr = listener.local_addr()?;
        tracing::info!(%addr, "listening for game instances");
        let (set, linked) = watch::channel(Vec::new());
        let held = Held {
            linked: set,
            storage: Arc::clone(&storage),
            calls,
        };
        tasks.spawn(accept(listener, held, shutdown.clone(), tasks.clone()));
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
            tracing::warn!("closing the storage failed: {e:#}");
        }
    }
}

/// What each link needs.
#[derive(Clone)]
struct Held {
    linked: Linked,
    storage: Arc<dyn ServiceStorage>,
    calls: Calls,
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
    held.linked.send_modify(|linked| {
        if let Some(at) = linked.iter().position(|name| *name == game) {
            linked.remove(at);
        }
    });
}

/// Makes the writes of one game instance, one at a time and in their order,
/// and hands its cluster calls to the providers. A write that the storage fails
/// on ends the link, so that it is sent again.
async fn serve(link: Link, game: &str, held: &Held) -> anyhow::Result<()> {
    let version = link.version();
    let (sender, mut receiver) = link.split();
    let (answers, mut answered) = mpsc::channel(OPEN_CALLS);
    let open = Arc::new(Semaphore::new(OPEN_CALLS));
    loop {
        let message = tokio::select! {
            message = receiver.recv() => message?,
            Some((answer, _place)) = answered.recv() => {
                sender.send(encode(&answer)?).await?;
                continue;
            }
        };
        let Some(message) = message else {
            return Ok(());
        };
        match decode(&message)? {
            ToService::Write {
                stream,
                seq,
                oldest,
                key,
                epoch,
                value,
            } => {
                anyhow::ensure!(version >= WRITES, "unknown message");
                // Under the name of the certificate, so that the copy of an
                // outbox file on another instance is a writer of its own.
                let writer = format!("{game}/{stream}");
                let id = WriteId {
                    writer: &writer,
                    seq,
                    oldest,
                };
                let written = held.storage.put(id, &key, epoch, &value).await?;
                let written = FromService::Written { seq, written };
                sender.send(encode(&written)?).await?;
            }
            ToService::Call {
                id,
                contract,
                function,
                args,
            } => {
                anyhow::ensure!(version >= CALLS, "unknown message");
                let size = contract.len() + function.len() + args.len();
                anyhow::ensure!(size <= MAX_CALL_BYTES, "a call is too long");
                // A game instance keeps far fewer open than this.
                let place = Arc::clone(&open).try_acquire_owned();
                let place = place.context("too many calls are open")?;
                held.calls.submit(Request {
                    id,
                    contract,
                    function,
                    args,
                    answers: answers.clone(),
                    place,
                });
            }
        }
    }
}
