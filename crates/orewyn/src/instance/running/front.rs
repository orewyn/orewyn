//! Where an instance takes its connections: players at the edge, or proxies on a
//! game instance, which runs no Java protocol code.

use crate::clock::Clock;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use tokio::net::UdpSocket;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::config::{Cluster, Config};
use crate::instance::cluster;
#[cfg(feature = "java")]
use crate::instance::java::Java;
use crate::instance::metrics::Metrics;

/// Answers Query on a bound socket until the token is cancelled.
pub(crate) type QueryServer = Box<
    dyn FnOnce(UdpSocket, CancellationToken) -> Pin<Box<dyn Future<Output = ()> + Send>> + Send,
>;

/// What the running kernel and host give to whoever takes the players.
#[cfg_attr(
    not(feature = "java"),
    expect(dead_code, reason = "only the edge reads some of them")
)]
pub(crate) struct Parts<'a> {
    pub(crate) link: crate::model::EdgeLink,
    pub(crate) worlds: crate::model::WorldSet,
    pub(crate) blocks: Arc<orewyn_shared::world::BlockRegistry>,
    pub(crate) access: Arc<crate::model::access::Access>,
    pub(crate) spawns: crate::model::Spawns,
    /// The tags of the last reload of the data packs.
    pub(crate) tags: crate::model::LiveTags,
    pub(crate) registries: &'a crate::model::RegistrySync,
    /// The players that a game instance holds in the cluster service.
    pub(crate) players: Option<cluster::PlayerHolds>,
    pub(crate) clock: Arc<dyn Clock>,
}

/// The open listener of an instance.
pub(crate) struct Listening {
    /// The game port, or the link port of a game instance.
    pub(crate) addr: SocketAddr,
    pub(crate) accept: JoinHandle<()>,
    pub(crate) query: Option<QueryServer>,
}

/// What this instance listens for, read from the config before anything starts.
pub(super) enum Front {
    /// A game instance: the links of the proxies.
    Proxies,
    #[cfg(feature = "java")]
    Players(Box<Java>),
}

impl Front {
    #[cfg_attr(
        not(feature = "java"),
        allow(unused_variables, reason = "only players are measured and timed")
    )]
    pub(super) fn prepare(
        config: &Config,
        metrics: &Metrics,
        clock: &Arc<dyn Clock>,
    ) -> anyhow::Result<Self> {
        if matches!(config.cluster, Cluster::Game { .. }) {
            return Ok(Self::Proxies);
        }
        #[cfg(feature = "java")]
        return Ok(Self::Players(Box::new(Java::prepare(
            config, metrics, clock,
        )?)));
        #[cfg(not(feature = "java"))]
        cluster::refuse_without_java().map(|()| Self::Proxies)
    }

    /// Starts accepting.
    pub(super) async fn open(
        self,
        config: &Config,
        parts: Parts<'_>,
        shutdown: &CancellationToken,
        (tasks, drain): (&TaskTracker, &cluster::Drain),
    ) -> anyhow::Result<Listening> {
        match self {
            #[cfg(feature = "java")]
            Self::Players(java) => java.open(config, parts, shutdown, tasks).await,
            Self::Proxies => {
                let Cluster::Game { member, listen, .. } = &config.cluster else {
                    anyhow::bail!("only a game instance listens for proxies");
                };
                let view = cluster::protocol::ViewSource {
                    worlds: parts.worlds,
                    dimensions: crate::instance::settings::dimension_types(config),
                    spawns: parts.spawns,
                    view_distance: config.worlds.view_distance,
                    simulation_distance: config.regions.simulation_distance_chunks,
                    tags: parts.registries.tags.clone(),
                    added: cluster::protocol::added_entries(parts.registries),
                };
                let (addr, accept) = cluster::accept_proxies(
                    member,
                    *listen,
                    shutdown.clone(),
                    (tasks.clone(), drain.clone()),
                    (parts.link, parts.access, parts.players, view),
                    parts.clock,
                )
                .await?;
                Ok(Listening {
                    addr,
                    accept,
                    query: None,
                })
            }
        }
    }
}

/// The longest that the config lets one plugin call take.
pub(crate) fn longest_call(config: &Config) -> Duration {
    // ponytail: a plugin that a reload adds after a start with no `raise-limits` keeps the
    // shorter wait, so a slow status answer of it gets the defaults. Make the wait follow the
    // live plugins if one needs it.
    let hard = config.plugin_limits.hard_deadline;
    if config.plugins.raised.is_empty() {
        hard
    } else {
        hard.max(Duration::from_millis(crate::plugin::MAX_HARD_DEADLINE_MS))
    }
}

/// A random version 4 UUID.
pub(crate) fn random_uuid() -> anyhow::Result<uuid::Uuid> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("no randomness: {e}"))?;
    Ok(uuid::Builder::from_random_bytes(bytes).into_uuid())
}
