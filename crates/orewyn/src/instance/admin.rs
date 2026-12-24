//! What listens on the network beside the game: the metrics endpoint, RCON, the
//! management protocol, the HTTP listener of the plugins and the Query protocol. All are off
//! unless the config turns them on.

use std::net::SocketAddr;
use std::sync::Arc;

use crate::config::Config;
use crate::kernel::KernelStats;
use crate::model::EdgeLink;
use crate::model::access::Notices;
use anyhow::Context as _;
use tokio::net::{TcpListener, UdpSocket};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::instance::management::{self, Management};
use crate::instance::metrics::{alloc_stats, http};
use crate::instance::running::QueryServer;
use crate::instance::{plugin_http, rcon};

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
    management: Option<SocketAddr>,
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
    /// Starts serving.
    pub(crate) fn serve(
        self,
        console: EdgeLink,
        notices: Notices,
        stats: Arc<KernelStats>,
        answer_query: Option<QueryServer>,
    ) -> Admin {
        let stop = CancellationToken::new();
        let tasks = TaskTracker::new();
        let metrics = self.metrics.as_ref().and_then(|l| l.local_addr().ok());
        let rcon = self.rcon.as_ref().and_then(|(l, _)| l.local_addr().ok());
        if let Some(listener) = self.metrics {
            if let Some(addr) = metrics {
                tracing::info!(%addr, "serving metrics");
            }
            tasks.spawn(http::serve(
                listener,
                stats,
                alloc_stats(),
                stop.clone(),
                tasks.clone(),
            ));
        }
        let management = self
            .management
            .as_ref()
            .and_then(|(l, _)| l.local_addr().ok());
        if let Some((listener, loaded)) = self.management {
            if let Some(addr) = management {
                tracing::info!(%addr, "management protocol listening");
            }
            tasks.spawn(management::serve(
                listener,
                loaded,
                management::Links {
                    kernel: console.clone(),
                    notices,
                },
                stop.clone(),
                tasks.clone(),
            ));
        }
        let http = self.http.as_ref().and_then(|l| l.local_addr().ok());
        if let (Some(listener), Some(addr)) = (self.http, http) {
            tracing::info!(%addr, "serving HTTP for plugins");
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
                tracing::info!(%addr, "RCON listening");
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
            tracing::info!(%addr, "answering Query");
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
        self.management
    }

    pub(crate) const fn http_addr(&self) -> Option<SocketAddr> {
        self.http
    }

    pub(crate) const fn query_addr(&self) -> Option<SocketAddr> {
        self.query
    }

    /// Stops them and lets answers that are being written go out.
    pub(crate) async fn shutdown(self) {
        self.stop.cancel();
        self.tasks.close();
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), self.tasks.wait()).await;
    }
}
