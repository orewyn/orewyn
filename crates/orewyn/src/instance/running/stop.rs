//! Stopping an instance.

use std::time::Duration;

use super::Instance;

/// How long shutdown waits for connections to end.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

impl Instance {
    /// Has the proxies of a game instance move its players away, stops
    /// accepting, ends every connection, and waits for them to close.
    pub async fn shutdown(self) {
        tracing::info!("shutting down");
        if let Some(health) = &self.health {
            health.stopping();
        }
        self.admin.shutdown().await;
        self.drain.run().await;
        self.shutdown.cancel();
        let _ = self.accept.await;
        self.tasks.close();
        if tokio::time::timeout(SHUTDOWN_GRACE, self.tasks.wait())
            .await
            .is_err()
        {
            tracing::warn!("some connections did not close within {SHUTDOWN_GRACE:?}");
        }
        self.host.shutdown();
        self.service_end.close().await;
        // After the last save, which its clients are told of.
        self.admin.shutdown_management().await;
        self.metrics.shutdown().await;
        if let Some(health) = self.health {
            health.shutdown();
        }
    }
}
