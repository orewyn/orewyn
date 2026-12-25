//! Taking the links of the game instances.

use std::sync::PoisonError;
use std::time::Duration;

use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use super::{Held, link};
use crate::net::link::{Incoming, Listener};

/// The wait after a failed accept, such as when no file handle is free.
const ACCEPT_RETRY: Duration = Duration::from_millis(100);

/// Takes links until `stop` is cancelled.
pub(super) async fn accept(
    listener: Listener,
    held: Held,
    stop: CancellationToken,
    tasks: TaskTracker,
) {
    loop {
        let incoming = tokio::select! {
            () = stop.cancelled() => break,
            incoming = listener.accept() => incoming,
        };
        match incoming {
            Ok(incoming) => {
                let (held, stop) = (held.clone(), stop.clone());
                tasks.spawn(async move {
                    stop.run_until_cancelled(hold(incoming, held)).await;
                });
            }
            Err(e) => {
                tracing::warn!(exception.message = %e, "accepting a link failed");
                tokio::time::sleep(ACCEPT_RETRY).await;
            }
        }
    }
}

/// Holds one link until the game instance ends it.
async fn hold(incoming: Incoming, held: Held) {
    let address = incoming.address();
    let link = match incoming.handshake().await {
        Ok(link) => link,
        // Debug: anyone who reaches the port can cause this as often as they like.
        Err(e) => {
            return tracing::debug!(network.peer.address = %address.ip(), network.peer.port = address.port(), exception.message = %e, "link refused");
        }
    };
    let game = link.peer().name.to_string();
    tracing::info!(service.peer.name = %game, "game instance linked");
    held.linked.send_modify(|linked| linked.push(game.clone()));
    match link::serve(link, &game, &held).await {
        Ok(()) => tracing::info!(service.peer.name = %game, "game instance unlinked"),
        Err(e) => {
            tracing::warn!(
                service.peer.name = %game,
                exception.message = %format_args!("{e:#}"),
                "link lost"
            );
        }
    }
    // Noted before the name goes, so that no claim sees it gone without a time.
    held.lost
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(game.clone(), Instant::now());
    held.linked.send_modify(|linked| {
        if let Some(at) = linked.iter().position(|name| *name == game) {
            linked.remove(at);
        }
        if !linked.contains(&game) {
            held.peers.gone(&game);
        }
    });
}
