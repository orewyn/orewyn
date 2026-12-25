//! A proxy instance: it keeps a link to each of its game instances.

mod forward;
#[cfg(feature = "java")]
mod front;
#[cfg(not(feature = "java"))]
#[path = "no_front.rs"]
mod front;

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::Context as _;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use self::front::Front;
use super::protocol::Voucher;
use super::{dial, identity, versions_of};
use crate::config::{Cluster, Config};
use crate::model::{EdgeLink, edge_channel};
use crate::net::link::{Identity, InstanceName, Role, Versions};
use crate::plugin::host::{Host, LoadReport};

/// The first and the longest wait before a game instance is dialled again.
const RETRY: (Duration, Duration) = (Duration::from_millis(200), Duration::from_secs(10));

/// How long a status request waits for the game instance.
const STATUS_WAIT: Duration = Duration::from_secs(2);

/// The channels of the linked game instances.
type Channels = Arc<Mutex<BTreeMap<String, EdgeLink>>>;

/// How long shutdown waits for the connections of the players to end.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

/// A running proxy instance.
pub struct Proxy {
    addr: SocketAddr,
    accept: JoinHandle<()>,
    front: Arc<Front>,
    linked: watch::Receiver<BTreeSet<String>>,
    channels: Channels,
    shutdown: CancellationToken,
    tasks: TaskTracker,
    /// The plugins of the role `proxy`.
    host: Host,
}

impl Proxy {
    /// Loads the certificate and the plugins of the role `proxy`, opens the game port and starts to dial the game
    /// instances. A game instance that is down is dialled again until it is up.
    /// A new player goes to the first linked game instance by name; while none
    /// is linked, their connections are closed.
    ///
    /// # Errors
    ///
    /// Fails if the config is not for a proxy, a name is not an instance name,
    /// the certificate or the vanilla data cannot be used, or the port is taken.
    pub async fn start(config: &Config) -> anyhow::Result<Self> {
        crate::instance::cluster::refuse_without_java()?;
        let Cluster::Proxy {
            member,
            games,
            external,
            secret_file,
            fallback,
            transfer_to,
        } = &config.cluster
        else {
            anyhow::bail!("`mode` is not \"proxy\"");
        };
        let identity = identity(member, Role::Proxy)?;
        let versions = versions_of(member);
        let games = games
            .iter()
            .map(|(name, address)| {
                let name: InstanceName = name.parse().context("cluster.games")?;
                Ok((name, address.clone()))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        for name in external.keys() {
            name.parse::<InstanceName>().context("cluster.external")?;
        }
        if !external.is_empty() {
            tracing::warn!(
                "external instances trust whoever reaches them: let only this proxy connect"
            );
        }
        let front = Arc::new(Front::prepare(config)?);
        front.external(external, secret_file)?;
        front.fallback(fallback);
        front.successor(transfer_to.as_ref());
        let (host, plugins) =
            crate::instance::running::off_the_runtime(|| super::plugins::start(config))?;
        front.plugins(plugins);
        let (addr, accept) = front.listen().await?;
        let (set, linked) = watch::channel(BTreeSet::new());
        let shutdown = CancellationToken::new();
        let tasks = TaskTracker::new();
        let channels = Channels::default();
        for (name, address) in games {
            let front = Arc::clone(&front);
            let (identity, set, stop) = (identity.clone(), set.clone(), shutdown.clone());
            let channels = Arc::clone(&channels);
            tasks.spawn(async move {
                let game = Game {
                    name,
                    address,
                    front,
                };
                stop.run_until_cancelled(keep((identity, versions), game, set, channels))
                    .await;
            });
        }
        Ok(Self {
            addr,
            accept,
            front,
            linked,
            channels,
            shutdown,
            tasks,
            host,
        })
    }

    /// Which plugins loaded and which did not.
    #[must_use]
    pub fn load_report(&self) -> &LoadReport {
        self.host.report()
    }

    /// The bound game port.
    #[must_use]
    pub const fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// The names of the game instances that are linked and can take players
    /// now, and every change.
    #[must_use]
    pub fn linked(&self) -> watch::Receiver<BTreeSet<String>> {
        self.linked.clone()
    }

    /// The channel to the kernel of a linked game instance, as an edge in
    /// that instance has it. It is of one link: after the link ends it takes
    /// nothing more, and the next link has a channel of its own.
    #[must_use]
    pub fn game(&self, name: &str) -> Option<EdgeLink> {
        let channels = self.channels.lock().unwrap_or_else(PoisonError::into_inner);
        channels.get(name).cloned()
    }

    /// Ends every player's connection and then every link. With
    /// `cluster.transfer-to`, the players in play are sent there first.
    pub async fn shutdown(self) {
        tracing::info!("shutting down");
        self.front.players.cancel();
        let _ = self.accept.await;
        self.front.connections.close();
        if tokio::time::timeout(SHUTDOWN_GRACE, self.front.connections.wait())
            .await
            .is_err()
        {
            tracing::warn!("some connections did not close within {SHUTDOWN_GRACE:?}");
        }
        self.shutdown.cancel();
        self.tasks.close();
        self.tasks.wait().await;
        self.host.shutdown();
    }
}

/// A game instance of the config.
struct Game {
    name: InstanceName,
    address: String,
    front: Arc<Front>,
}

/// Keeps one game instance linked, for as long as the proxy runs.
async fn keep(
    (identity, versions): (Identity, Versions),
    game: Game,
    linked: watch::Sender<BTreeSet<String>>,
    channels: Channels,
) {
    let Game {
        name,
        address,
        front,
    } = game;
    let mut wait = RETRY.0;
    // The receivers are gone only when the proxy is.
    while !linked.is_closed() {
        match dial(&identity, &name, Role::Game, &address, versions).await {
            Ok(link) => {
                wait = RETRY.0;
                tracing::info!(service.peer.name = %name, "game instance linked");
                let (sender, receiver) = link.split();
                let (edge, events) = edge_channel(4096, 256, STATUS_WAIT);
                let set = |edge: Option<EdgeLink>| {
                    let mut channels = channels.lock().unwrap_or_else(PoisonError::into_inner);
                    match edge {
                        Some(edge) => channels.insert(name.to_string(), edge),
                        None => channels.remove(name.as_str()),
                    };
                };
                let players = front.game(name.as_str(), edge.clone(), linked.clone());
                set(Some(edge));
                let voucher = Voucher::new(identity.signer().clone(), name.clone());
                // The block owns the edge, which leaves with the link.
                let ended = async move {
                    forward::forward(sender, receiver, events, voucher, &players).await
                }
                .await;
                set(None);
                linked.send_modify(|linked| {
                    linked.remove(name.as_str());
                });
                tracing::warn!(
                    service.peer.name = %name,
                    exception.message = %ended,
                    "game instance unlinked"
                );
            }
            Err(e) => {
                tracing::warn!(
                    service.peer.name = %name,
                    server.address = %address,
                    exception.message = %e,
                    "cannot link"
                );
            }
        }
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(RETRY.1);
    }
}
