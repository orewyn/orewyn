//! The link listener of a game instance.

mod listing;
mod named;
mod others;
mod owners;
mod send;
mod serve;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use self::owners::Owners;
use super::identity;
use super::protocol::{Gate, VERSION, ViewSource};
use crate::config::Member;
use crate::model::EdgeLink;
use crate::model::access::Access;
use crate::net::link::{Incoming, Limits, Listener, Role};

/// The wait after a failed accept, such as when no file handle is free.
const ACCEPT_RETRY: Duration = Duration::from_millis(100);

/// Listens for links from the proxies of the cluster.
pub(crate) async fn accept_proxies(
    member: &Member,
    listen: SocketAddr,
    shutdown: CancellationToken,
    tasks: TaskTracker,
    kernel: (EdgeLink, Arc<Access>, ViewSource),
) -> anyhow::Result<(SocketAddr, JoinHandle<()>)> {
    let identity = identity(member, Role::Game)?;
    let gate = Gate::new(identity.name().clone())?;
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
    let kernel = (kernel.0, kernel.1, Owners::default(), gate, kernel.2);
    let accept = tokio::spawn(async move {
        loop {
            let incoming = tokio::select! {
                () = shutdown.cancelled() => break,
                incoming = listener.accept() => incoming,
            };
            match incoming {
                Ok(incoming) => {
                    tasks.spawn(hold(incoming, kernel.clone(), shutdown.clone()));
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
async fn hold(
    incoming: Incoming,
    kernel: (EdgeLink, Arc<Access>, Owners, Gate, ViewSource),
    shutdown: CancellationToken,
) {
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
    let peer = link.peer().clone();
    let proxy = peer.name.clone();
    tracing::info!(%proxy, "proxy linked");
    let (sender, receiver) = link.split();
    let ended = tokio::select! {
        () = shutdown.cancelled() => return,
        ended = serve::serve(peer, sender, receiver, kernel) => ended,
    };
    match ended {
        Ok(()) => tracing::info!(%proxy, "proxy unlinked"),
        Err(e) => tracing::warn!(%proxy, "link lost: {e}"),
    }
}
