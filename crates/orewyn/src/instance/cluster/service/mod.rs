//! `mode = "service"`: the instance that keeps the data a cluster shares, and
//! the link a game instance holds to it
//! ([ADR i0274](../../../../docs/adr/i0274-service-instance-and-its-storage.md)).

mod client;
mod sqlite;
mod storage;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

pub(in crate::instance) use client::ServiceLink;
pub use storage::{ServiceStorage, open_service_storage};

use super::identity;
use super::protocol::VERSION;
use crate::config::{Cluster, Config};
use crate::net::link::{Incoming, Limits, Listener, Role};

/// The wait after a failed accept, such as when no file handle is free.
const ACCEPT_RETRY: Duration = Duration::from_millis(100);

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
        tasks.spawn(accept(listener, set, shutdown.clone(), tasks.clone()));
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

async fn accept(listener: Listener, linked: Linked, stop: CancellationToken, tasks: TaskTracker) {
    loop {
        let incoming = tokio::select! {
            () = stop.cancelled() => break,
            incoming = listener.accept() => incoming,
        };
        match incoming {
            Ok(incoming) => {
                let (linked, stop) = (linked.clone(), stop.clone());
                tasks.spawn(async move {
                    stop.run_until_cancelled(hold(incoming, linked)).await;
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
async fn hold(incoming: Incoming, linked: Linked) {
    let address = incoming.address();
    let link = match incoming.handshake().await {
        Ok(link) => link,
        // Debug: anyone who reaches the port can cause this as often as they like.
        Err(e) => return tracing::debug!(%address, "link refused: {e}"),
    };
    let game = link.peer().name.to_string();
    tracing::info!(%game, "game instance linked");
    let (_sender, mut receiver) = link.split();
    linked.send_modify(|linked| linked.push(game.clone()));
    // No service has a message yet, so a message ends the link.
    match receiver.recv().await {
        Ok(None) => tracing::info!(%game, "game instance unlinked"),
        Ok(Some(_)) => tracing::warn!(%game, "link ended: unknown message"),
        Err(e) => tracing::warn!(%game, "link lost: {e}"),
    }
    linked.send_modify(|linked| {
        if let Some(at) = linked.iter().position(|name| *name == game) {
            linked.remove(at);
        }
    });
}
