//! The link listener of a game instance.

use std::net::SocketAddr;
use std::time::Duration;

use anyhow::Context as _;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use super::{VERSION, identity};
use crate::config::Member;
use crate::net::link::{Incoming, Limits, Listener, Role};

/// The wait after a failed accept, such as when no file handle is free.
const ACCEPT_RETRY: Duration = Duration::from_millis(100);

/// Listens for links from the proxies of the cluster.
pub(crate) async fn accept_proxies(
    member: &Member,
    listen: SocketAddr,
    shutdown: CancellationToken,
    tasks: TaskTracker,
) -> anyhow::Result<(SocketAddr, JoinHandle<()>)> {
    let identity = identity(member, Role::Game)?;
    let listener = Listener::bind(
        listen,
        &identity,
        &[Role::Proxy],
        VERSION,
        Limits::default(),
    )
    .await
    .with_context(|| format!("binding {listen}"))?;
    let addr = listener.local_addr()?;
    tracing::info!(%addr, "listening for proxies");
    let accept = tokio::spawn(async move {
        loop {
            let incoming = tokio::select! {
                () = shutdown.cancelled() => break,
                incoming = listener.accept() => incoming,
            };
            match incoming {
                Ok(incoming) => {
                    tasks.spawn(serve(incoming, shutdown.clone()));
                }
                Err(e) => {
                    tracing::warn!("accepting a link failed: {e}");
                    tokio::time::sleep(ACCEPT_RETRY).await;
                }
            }
        }
    });
    Ok((addr, accept))
}

/// Holds one link until the proxy ends it or the instance stops.
async fn serve(incoming: Incoming, shutdown: CancellationToken) {
    let address = incoming.address();
    let link = tokio::select! {
        () = shutdown.cancelled() => return,
        link = incoming.handshake() => link,
    };
    let link = match link {
        Ok(link) => link,
        // Debug: anyone who reaches the port can cause this as often as they like.
        Err(e) => return tracing::debug!(%address, "link refused: {e}"),
    };
    let proxy = link.peer().name.clone();
    tracing::info!(%proxy, "proxy linked");
    let (_sender, mut receiver) = link.split();
    let ended = tokio::select! {
        () = shutdown.cancelled() => return,
        message = receiver.recv() => message,
    };
    // ponytail: no message has a meaning yet, so one ends the link. The messages
    // of the internal protocol replace this with a loop that reads them.
    match ended {
        Ok(None) => tracing::info!(%proxy, "proxy unlinked"),
        Ok(Some(_)) => tracing::warn!(%proxy, "link closed: unexpected message"),
        Err(e) => tracing::warn!(%proxy, "link lost: {e}"),
    }
}
