//! How connections are taken and players are checked.

use std::sync::Arc;
use std::time::Duration;

use loam_auth::session::SessionService;
use loam_config::{Config, Mode};
use loam_edge::{Auth, EdgeContext};
use loam_net::Listener;
use tokio_util::task::TaskTracker;

/// How the config says players are checked.
pub(super) fn auth(config: &Config) -> anyhow::Result<Auth> {
    Ok(match config.mode {
        Mode::Online => Auth::Online(Arc::new(SessionService::new(
            &config.services_discovery_url,
            config.session_timeout,
        )?)),
        Mode::Offline => {
            tracing::warn!("offline mode: players are not checked; use it only for development");
            Auth::Offline
        }
    })
}

pub(super) async fn run(listener: Listener, ctx: Arc<EdgeContext>, tasks: TaskTracker) {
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
