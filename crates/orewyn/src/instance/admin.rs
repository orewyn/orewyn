//! What listens on the network beside the game: the metrics endpoint, RCON, the
//! management protocol, the HTTP listener of the plugins and the Query protocol. All are off
//! unless the config turns them on.

use std::net::SocketAddr;
use std::sync::Arc;

use crate::config::Config;
use crate::kernel::KernelStats;
use crate::model::{EdgeLink, Notice};
use anyhow::Context as _;
use tokio::net::{TcpListener, UdpSocket};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::instance::management::Management;
mod server;

use crate::instance::metrics::{alloc_stats, http};
use crate::instance::running::QueryServer;
use crate::instance::{plugin_http, rcon};
pub(crate) use server::ManagementServer;

/// The bound listeners, before the kernel runs.
pub(crate) struct Listeners {
    metrics: Option<TcpListener>,
    rcon: Option<(TcpListener, String)>,
    management: Option<(TcpListener, Management)>,
    http: Option<TcpListener>,
    query: Option<UdpSocket>,
}

/// The running tools.
pub(crate) struct Admin {
    metrics: Option<SocketAddr>,
    rcon: Option<SocketAddr>,
    management: ManagementServer,
    http: Option<SocketAddr>,
    query: Option<SocketAddr>,
    stop: CancellationToken,
    tasks: TaskTracker,
}

async fn bind(addr: SocketAddr, what: &str) -> anyhow::Result<TcpListener> {
    TcpListener::bind(addr)
        .await
        .with_context(|| format!("binding {what} to {addr}"))
}

/// Binds what the config turns on, so that a taken port stops the start.
pub(crate) async fn listen(config: &Config) -> anyhow::Result<Listeners> {
    let metrics = match config.metrics {
        Some(addr) => Some(bind(addr, "the metrics endpoint").await?),
        None => None,
    };
    let rcon = match &config.rcon {
        Some(r) => Some((bind(r.bind, "RCON").await?, r.password.clone())),
        None => None,
    };
    let management = match &config.management {
        Some(m) => {
            let loaded = Management::load(m)?;
            Some((bind(m.bind, "the management protocol").await?, loaded))
        }
        None => None,
    };
    let http = match config.http {
        Some(addr) => Some(bind(addr, "the HTTP listener").await?),
        None => None,
    };
    let query = match config.query {
        Some(addr) => Some(
            UdpSocket::bind(addr)
                .await
                .with_context(|| format!("binding Query to {addr}"))?,
        ),
        None => None,
    };
    Ok(Listeners {
        metrics,
        rcon,
        management,
        http,
        query,
    })
}

impl Listeners {
    /// Starts serving the rest.
    pub(crate) fn serve(
        self,
        console: EdgeLink,
        management: ManagementServer,
        stats: Arc<KernelStats>,
        answer_query: Option<QueryServer>,
    ) -> Admin {
        let stop = CancellationToken::new();
        let tasks = TaskTracker::new();
        let metrics = self.metrics.as_ref().and_then(|l| l.local_addr().ok());
        let rcon = self.rcon.as_ref().and_then(|(l, _)| l.local_addr().ok());
        if let Some(listener) = self.metrics {
            if let Some(addr) = metrics {
                tracing::info!(
                    server.address = %addr.ip(),
                    server.port = addr.port(),
                    "serving metrics"
                );
            }
            tasks.spawn(http::serve(
                listener,
                stats,
                alloc_stats(),
                stop.clone(),
                tasks.clone(),
            ));
        }
        let http = self.http.as_ref().and_then(|l| l.local_addr().ok());
        if let (Some(listener), Some(addr)) = (self.http, http) {
            tracing::info!(
                server.address = %addr.ip(),
                server.port = addr.port(),
                "serving HTTP for plugins"
            );
            tasks.spawn(plugin_http::serve(
                listener,
                addr,
                console.clone(),
                stop.clone(),
                tasks.clone(),
            ));
        }
        if let Some((listener, password)) = self.rcon {
            if let Some(addr) = rcon {
                tracing::info!(
                    server.address = %addr.ip(),
                    server.port = addr.port(),
                    "RCON listening"
                );
            }
            crate::instance::redact::protect(&password);
            tasks.spawn(rcon::serve(
                listener,
                password,
                console,
                stop.clone(),
                tasks.clone(),
            ));
        }
        let query = self.query.as_ref().and_then(|s| s.local_addr().ok());
        if let (Some(socket), Some(addr), Some(answer)) = (self.query, query, answer_query) {
            tracing::info!(
                server.address = %addr.ip(),
                server.port = addr.port(),
                "answering Query"
            );
            tasks.spawn(answer(socket, stop.clone()));
        }
        Admin {
            metrics,
            rcon,
            management,
            http,
            query,
            stop,
            tasks,
        }
    }
}

impl Admin {
    pub(crate) const fn metrics_addr(&self) -> Option<SocketAddr> {
        self.metrics
    }

    pub(crate) const fn rcon_addr(&self) -> Option<SocketAddr> {
        self.rcon
    }

    pub(crate) const fn management_addr(&self) -> Option<SocketAddr> {
        self.management.address
    }

    pub(crate) const fn http_addr(&self) -> Option<SocketAddr> {
        self.http
    }

    pub(crate) const fn query_addr(&self) -> Option<SocketAddr> {
        self.query
    }

    /// Tells management clients that the instance stops, and stops the other
    /// tools. The management protocol goes on until
    /// [`Admin::shutdown_management`].
    pub(crate) async fn shutdown(&self) {
        self.management.notices.send(vec![Notice::Stopping]);
        stop(&self.stop, &self.tasks).await;
    }

    pub(crate) async fn shutdown_management(&self) {
        stop(&self.management.stop, &self.management.tasks).await;
    }
}

/// Stops the tasks and lets answers that are being written go out.
async fn stop(token: &CancellationToken, tasks: &TaskTracker) {
    token.cancel();
    tasks.close();
    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), tasks.wait()).await;
}
