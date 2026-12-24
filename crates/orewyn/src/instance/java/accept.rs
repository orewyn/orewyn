//! How connections are taken.

use std::sync::Arc;
use std::time::Duration;

use crate::edge::EdgeContext;
use crate::net::Listener;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

pub(super) async fn run(
    listener: Listener,
    edge: impl Fn() -> Option<Arc<EdgeContext>>,
    shutdown: CancellationToken,
    tasks: TaskTracker,
) {
    loop {
        let accepted = tokio::select! {
            a = listener.accept() => a,
            () = shutdown.cancelled() => return,
        };
        match accepted {
            Ok((conn, permit, admission)) => {
                // A proxy with no linked game instance has no edge to serve with.
                let Some(ctx) = edge() else { continue };
                tasks.spawn(async move {
                    crate::edge::serve(conn, admission, ctx).await;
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
