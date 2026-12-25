//! `mode = "service"`: the instance that keeps the data a cluster shares, and
//! the link a game instance holds to it
//! ([ADR i0274](../../../../docs/adr/i0274-service-instance-and-its-storage.md)).

mod backup;
mod client;
mod links;
pub(super) mod messages;
mod providers;
mod sqlite;
mod storage;

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context as _;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use backup::back_up_service;
pub(in crate::instance) use client::ServiceLink;
use links::{Held, accept};
pub(super) use sqlite::open_database;
pub use storage::{Claim, ServiceStorage, WriteId, open_service_storage};

use super::identity;
use super::protocol::VERSION;
use crate::config::{Cluster, Config};
use crate::net::link::{Limits, Listener, Role};
use crate::plugin::host::{Host, LoadReport};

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
        let held = Held::new(set, Arc::clone(&storage), calls);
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
            tracing::warn!("closing the storage failed: {e:#}");
        }
    }
}
