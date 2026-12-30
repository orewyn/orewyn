//! The link listener of a game instance.

mod drain;
mod enter;
mod listing;
mod named;
mod others;
mod owners;
mod send;
mod serve;
mod take;

use crate::clock::{self, Clock};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

pub(crate) use self::drain::Drain;
use self::owners::Owners;
use super::protocol::{Gate, ViewSource};
use super::{PlayerHolds, identity, versions_of};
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
    (tasks, drain): (TaskTracker, Drain),
    kernel: (EdgeLink, Arc<Access>, Option<PlayerHolds>, ViewSource),
    clock: Arc<dyn Clock>,
) -> anyhow::Result<(SocketAddr, JoinHandle<()>)> {
    let identity = identity(member, Role::Game)?;
    let gate = Gate::new(identity.name().clone(), clock)?;
    let listener = Listener::bind(
        listen,
        &identity,
        &[Role::Proxy],
        versions_of(member),
        Limits::default(),
    )
    .await
    .with_context(|| format!("binding {listen}"))?;
    let addr = listener.local_addr()?;
    tracing::info!(server.address = %addr.ip(), server.port = addr.port(), "listening for proxies");
    let owners = Owners::default();
    if let Some(players) = &kernel.2 {
        let (owners, edge) = (owners.clone(), kernel.0.clone());
        players.on_wanted(move |player| owners.end(player, || edge.left(player)));
    }
    let kernel = Kernel {
        edge: kernel.0,
        access: kernel.1,
        players: kernel.2,
        owners,
        gate,
        view: kernel.3,
        drain,
    };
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
                    tracing::warn!(exception.message = %e, "accepting a link failed");
                    clock::sleep(ACCEPT_RETRY).await;
                }
            }
        }
    });
    Ok((addr, accept))
}

/// What the links of a game instance share.
#[derive(Clone)]
struct Kernel {
    edge: EdgeLink,
    access: Arc<Access>,
    /// Who a cluster service keeps.
    players: Option<PlayerHolds>,
    owners: Owners,
    gate: Gate,
    view: ViewSource,
    /// Set off before the instance stops.
    drain: Drain,
}

/// Holds one link until the proxy ends it or the instance stops.
async fn hold(incoming: Incoming, kernel: Kernel, shutdown: CancellationToken) {
    let address = incoming.address();
    let link = tokio::select! {
        () = shutdown.cancelled() => return,
        link = incoming.handshake() => link,
    };
    let link = match link {
        Ok(link) => link,
        // Debug: anyone who reaches the port can cause this as often as they like.
        Err(e) => {
            return tracing::debug!(network.peer.address = %address.ip(), network.peer.port = address.port(), exception.message = %e, "link refused");
        }
    };
    let peer = link.peer().clone();
    let proxy = peer.name.clone();
    tracing::info!(service.peer.name = %proxy, "proxy linked");
    let (sender, receiver) = link.split();
    let ended = tokio::select! {
        () = shutdown.cancelled() => return,
        ended = serve::serve(peer, sender, receiver, kernel) => ended,
    };
    match ended {
        Ok(()) => tracing::info!(service.peer.name = %proxy, "proxy unlinked"),
        Err(e) => tracing::warn!(service.peer.name = %proxy, exception.message = %e, "link lost"),
    }
}
