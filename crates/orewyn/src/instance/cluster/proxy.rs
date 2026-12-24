//! A proxy instance: it keeps a link to each of its game instances.

use std::collections::BTreeSet;
use std::time::Duration;

use anyhow::Context as _;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use super::{VERSION, identity};
use crate::config::{Cluster, Config};
use crate::net::link::{Identity, InstanceName, Limits, Link, LinkError, Role, connect};

/// The first and the longest wait before a game instance is dialled again.
const RETRY: (Duration, Duration) = (Duration::from_millis(200), Duration::from_secs(10));

/// A running proxy instance. It takes no players yet: it only keeps its links.
pub struct Proxy {
    linked: watch::Receiver<BTreeSet<String>>,
    shutdown: CancellationToken,
    tasks: TaskTracker,
}

impl Proxy {
    /// Loads the certificate and starts to dial the game instances. A game
    /// instance that is down is dialled again until it is up.
    ///
    /// # Errors
    ///
    /// Fails if the config is not for a proxy, a name is not an instance name
    /// or the certificate cannot be used.
    pub fn start(config: &Config) -> anyhow::Result<Self> {
        crate::instance::cluster::refuse_without_java()?;
        let Cluster::Proxy { member, games } = &config.cluster else {
            anyhow::bail!("`mode` is not \"proxy\"");
        };
        let identity = identity(member, Role::Proxy)?;
        let games = games
            .iter()
            .map(|(name, address)| {
                let name: InstanceName = name.parse().context("cluster.games")?;
                Ok((name, address.clone()))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let (set, linked) = watch::channel(BTreeSet::new());
        let shutdown = CancellationToken::new();
        let tasks = TaskTracker::new();
        for (name, address) in games {
            let (identity, set, stop) = (identity.clone(), set.clone(), shutdown.clone());
            tasks.spawn(async move {
                stop.run_until_cancelled(keep(identity, name, address, set))
                    .await;
            });
        }
        tracing::warn!("players cannot join through a proxy yet");
        Ok(Self {
            linked,
            shutdown,
            tasks,
        })
    }

    /// The names of the game instances that are linked now, and every change.
    #[must_use]
    pub fn linked(&self) -> watch::Receiver<BTreeSet<String>> {
        self.linked.clone()
    }

    /// Ends every link.
    pub async fn shutdown(self) {
        tracing::info!("shutting down");
        self.shutdown.cancel();
        self.tasks.close();
        self.tasks.wait().await;
    }
}

/// Keeps one game instance linked, for as long as the proxy runs.
async fn keep(
    identity: Identity,
    name: InstanceName,
    address: String,
    linked: watch::Sender<BTreeSet<String>>,
) {
    let mut wait = RETRY.0;
    // The receivers are gone only when the proxy is.
    while !linked.is_closed() {
        match dial(&identity, &name, &address).await {
            Ok(link) => {
                wait = RETRY.0;
                tracing::info!(game = %name, "game instance linked");
                let (_sender, mut receiver) = link.split();
                linked.send_modify(|set| {
                    set.insert(name.to_string());
                });
                // As on the game instance, no message has a meaning yet.
                let ended = receiver.recv().await;
                linked.send_modify(|set| {
                    set.remove(name.as_str());
                });
                tracing::warn!(game = %name, "game instance unlinked: {}", why(&ended));
            }
            Err(e) => tracing::warn!(game = %name, %address, "cannot link: {e}"),
        }
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(RETRY.1);
    }
}

fn why(ended: &Result<Option<Vec<u8>>, LinkError>) -> String {
    match ended {
        Ok(None) => "it closed the link".to_owned(),
        Ok(Some(_)) => "unexpected message".to_owned(),
        Err(e) => e.to_string(),
    }
}

/// Resolves the address and opens the link, to the first address that answers.
async fn dial(identity: &Identity, name: &InstanceName, address: &str) -> anyhow::Result<Link> {
    let limits = Limits::default();
    let mut last = None;
    let addresses: Vec<_> = tokio::net::lookup_host(address).await?.collect();
    for addr in addresses {
        match connect(addr, identity, name, Role::Game, VERSION, limits).await {
            Ok(link) => return Ok(link),
            Err(e) => last = Some(e),
        }
    }
    match last {
        Some(e) => Err(e.into()),
        None => anyhow::bail!("{address} names no address"),
    }
}
