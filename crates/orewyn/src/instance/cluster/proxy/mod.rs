//! A proxy instance: it keeps a link to each of its game instances.

mod forward;
#[cfg(feature = "java")]
mod front;
#[cfg(not(feature = "java"))]
#[path = "no_front.rs"]
mod front;
mod keep;

use crate::clock::{Clock, SystemClock};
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
use self::keep::{Game, keep};
use super::{identity, versions_of};
use crate::config::{Cluster, Config};
use crate::instance::health::{Health, Probe};
use crate::instance::metrics::{self, Metrics};
use crate::model::EdgeLink;
use crate::net::link::{InstanceName, Role};
use crate::plugin::host::{Host, LoadReport};

/// The channels of the linked game instances.
type Channels = Arc<Mutex<BTreeMap<String, EdgeLink>>>;

/// How long shutdown waits for the connections of the players to end.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

/// The game instances of `cluster.games`, whose names and those of
/// `cluster.external` are instance names.
fn named<'a>(
    games: &BTreeMap<String, String>,
    external: impl ExactSizeIterator<Item = &'a String>,
) -> anyhow::Result<Vec<(InstanceName, String)>> {
    let games = games
        .iter()
        .map(|(name, address)| {
            let name: InstanceName = name.parse().context("cluster.games")?;
            Ok((name, address.clone()))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    let count = external.len();
    for name in external {
        name.parse::<InstanceName>().context("cluster.external")?;
    }
    if count > 0 {
        tracing::warn!(
            "external instances trust whoever reaches them: let only this proxy connect"
        );
    }
    Ok(games)
}

/// A proxy is ready while a linked game instance takes players.
fn probe(linked: watch::Receiver<BTreeSet<String>>, front: Arc<Front>) -> Probe {
    Probe::Proxy(Box::new(move || {
        linked.borrow().iter().any(|name| front.takes_players(name))
    }))
}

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
    metrics: Metrics,
    health: Health,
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
        let games = named(games, external.keys())?;
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let health = Health::start(config, Arc::clone(&clock))?;
        let mut metrics = Metrics::prepare(config)?;
        let endpoint = metrics::bind(config).await?;
        let front = Arc::new(Front::prepare(config, &metrics, &clock)?);
        front.external(external, secret_file)?;
        front.fallback(fallback);
        front.successor(transfer_to.as_ref());
        let (host, plugins) =
            crate::instance::running::off_the_runtime(|| super::plugins::start(config, &metrics))?;
        front.plugins(plugins);
        let (addr, accept) = front.listen().await?;
        let (set, linked) = watch::channel(BTreeSet::new());
        let shutdown = CancellationToken::new();
        let tasks = TaskTracker::new();
        let channels = Channels::default();
        let (links, players) = (linked.clone(), Arc::clone(&front));
        metrics.of_links(move || links.borrow().len());
        metrics.of_players(move || players.online());
        metrics.serve(endpoint, &shutdown, &tasks);
        for (name, address) in games {
            let front = Arc::clone(&front);
            let (identity, set, stop) = (identity.clone(), set.clone(), shutdown.clone());
            let channels = Arc::clone(&channels);
            let instruments = metrics.instruments();
            let clock = Arc::clone(&clock);
            tasks.spawn(async move {
                let game = Game {
                    name,
                    address,
                    front,
                    instruments,
                    clock,
                };
                stop.run_until_cancelled(keep((identity, versions), game, set, channels))
                    .await;
            });
        }
        health.started(probe(linked.clone(), Arc::clone(&front)));
        Ok(Self {
            addr,
            accept,
            front,
            linked,
            channels,
            shutdown,
            tasks,
            host,
            metrics,
            health,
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

    /// The address of the metrics endpoint, when the config turns it on.
    #[must_use]
    pub const fn metrics_addr(&self) -> Option<SocketAddr> {
        self.metrics.address()
    }

    /// The address of the health listener, when the config turns it on.
    #[must_use]
    pub fn health_addr(&self) -> Option<SocketAddr> {
        self.health.address()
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
        self.health.stopping();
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
        self.metrics.shutdown().await;
        self.health.shutdown();
    }
}
