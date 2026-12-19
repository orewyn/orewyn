//! Starting and stopping an instance.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use loam_config::Config;
use loam_edge::{EdgeContext, EdgeSettings};
use loam_net::{ConnectionConfig, Limits, Listener};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::favicon;

/// How long shutdown waits for connections to end.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

/// A running instance.
pub struct Instance {
    addr: SocketAddr,
    shutdown: CancellationToken,
    tasks: TaskTracker,
    accept: JoinHandle<()>,
}

impl Instance {
    /// Binds the listener and starts accepting connections.
    ///
    /// # Errors
    ///
    /// Fails if the favicon is invalid or the address cannot be bound.
    pub async fn start(config: &Config) -> anyhow::Result<Self> {
        let favicon = config.favicon.as_deref().map(favicon::load).transpose()?;
        let shutdown = CancellationToken::new();
        let ctx = Arc::new(EdgeContext::new(
            EdgeSettings {
                motd: config.motd.clone(),
                favicon,
                max_players: config.max_players,
                handshake_timeout: config.login_timeout,
            },
            shutdown.clone(),
        ));
        let limits = Limits {
            max_connections: config.max_connections,
            max_per_address: config.max_connections_per_address,
        };
        let listener = Listener::bind(config.bind, limits, ConnectionConfig::default())
            .await
            .with_context(|| format!("binding {}", config.bind))?;
        let addr = listener.local_addr()?;
        let tasks = TaskTracker::new();
        let accept = tokio::spawn(accept_loop(listener, ctx, tasks.clone()));
        tracing::info!(%addr, "listening");
        Ok(Self {
            addr,
            shutdown,
            tasks,
            accept,
        })
    }

    /// The bound address.
    #[must_use]
    pub const fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// Stops accepting, ends every connection, and waits for them to close.
    pub async fn shutdown(self) {
        tracing::info!("shutting down");
        self.shutdown.cancel();
        let _ = self.accept.await;
        self.tasks.close();
        if tokio::time::timeout(SHUTDOWN_GRACE, self.tasks.wait())
            .await
            .is_err()
        {
            tracing::warn!("some connections did not close within {SHUTDOWN_GRACE:?}");
        }
    }
}

async fn accept_loop(listener: Listener, ctx: Arc<EdgeContext>, tasks: TaskTracker) {
    loop {
        let accepted = tokio::select! {
            a = listener.accept() => a,
            () = ctx.shutdown.cancelled() => return,
        };
        match accepted {
            Ok((conn, permit, admission)) => {
                let ctx = Arc::clone(&ctx);
                tasks.spawn(async move {
                    loam_edge::serve(conn, admission, ctx).await;
                    drop(permit);
                });
            }
            Err(e) => {
                // Accept fails on resource exhaustion (such as too many
                // open files); back off instead of spinning.
                tracing::warn!("accept failed: {e}");
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
    }
}
