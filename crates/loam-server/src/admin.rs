//! The operator tools that listen on the network: the metrics endpoint and
//! RCON. Both are off unless the config turns them on.

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context as _;
use loam_config::Config;
use loam_kernel::KernelStats;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::command::BuiltinCommands;
use crate::metrics::{alloc_stats, http};
use crate::rcon;

/// The bound listeners, before the kernel runs.
pub(crate) struct Listeners {
    metrics: Option<TcpListener>,
    rcon: Option<(TcpListener, String)>,
}

/// The running tools.
pub(crate) struct Admin {
    metrics: Option<SocketAddr>,
    rcon: Option<SocketAddr>,
    stop: CancellationToken,
    tasks: TaskTracker,
    /// Cancelled when an operator asks the instance to stop.
    pub(crate) stop_requested: CancellationToken,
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
    Ok(Listeners { metrics, rcon })
}

impl Listeners {
    /// Starts serving.
    pub(crate) fn serve(self, stats: Arc<KernelStats>, max_players: u32) -> Admin {
        let stop = CancellationToken::new();
        let stop_requested = CancellationToken::new();
        let tasks = TaskTracker::new();
        let metrics = self.metrics.as_ref().and_then(|l| l.local_addr().ok());
        let rcon = self.rcon.as_ref().and_then(|(l, _)| l.local_addr().ok());
        if let Some(listener) = self.metrics {
            if let Some(addr) = metrics {
                tracing::info!(%addr, "serving metrics");
            }
            tasks.spawn(http::serve(
                listener,
                Arc::clone(&stats),
                alloc_stats(),
                stop.clone(),
                tasks.clone(),
            ));
        }
        if let Some((listener, password)) = self.rcon {
            if let Some(addr) = rcon {
                tracing::info!(%addr, "RCON listening");
            }
            crate::redact::protect(&password);
            let commands = BuiltinCommands::new(stats, max_players, stop_requested.clone());
            tasks.spawn(rcon::serve(
                listener,
                password,
                Arc::new(commands),
                stop.clone(),
                tasks.clone(),
            ));
        }
        Admin {
            metrics,
            rcon,
            stop,
            tasks,
            stop_requested,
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

    /// Stops both and lets answers that are being written go out.
    pub(crate) async fn shutdown(self) {
        self.stop.cancel();
        self.tasks.close();
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), self.tasks.wait()).await;
    }
}
