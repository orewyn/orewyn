//! How connections are taken.

use crate::clock;
use std::sync::Arc;
use std::time::Duration;

use crate::edge::EdgeContext;
use crate::net::{Incoming, Listener};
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
            Ok(incoming) => {
                // A proxy with no linked game instance has no edge to serve with.
                let Some(ctx) = edge() else { continue };
                tasks.spawn(serve(incoming, ctx));
            }
            Err(e) => {
                // Accept fails on resource exhaustion (such as too many
                // open files); back off instead of spinning.
                tracing::warn!(exception.message = %e, "accept failed");
                clock::sleep(Duration::from_millis(100)).await;
            }
        }
    }
}

async fn serve(incoming: Incoming, ctx: Arc<EdgeContext>) {
    let peer = incoming.peer();
    let opening = tokio::time::timeout(ctx.settings.handshake_timeout, incoming.open());
    let opened = tokio::select! {
        opened = opening => opened,
        () = ctx.shutdown.cancelled() => return,
    };
    match opened {
        Ok(Ok((conn, permit, admission))) => {
            Box::pin(crate::edge::serve(conn, admission, ctx)).await;
            drop(permit);
        }
        // Debug: anyone who reaches the port can cause these as often as they like.
        Ok(Err(e)) => {
            tracing::debug!(
                network.peer.address = %peer.ip(),
                network.peer.port = peer.port(),
                exception.message = %e,
                "connection refused"
            );
        }
        Err(_) => {
            tracing::debug!(
                network.peer.address = %peer.ip(),
                network.peer.port = peer.port(),
                "connection refused: no PROXY protocol header in time"
            );
        }
    }
}
