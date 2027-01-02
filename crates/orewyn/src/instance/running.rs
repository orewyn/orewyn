//! Starting and stopping an instance.

mod front;
mod handle;
mod load;
mod operators;
mod stop;
pub(crate) use front::{Listening, Parts, QueryServer, longest_call, random_uuid};
pub(crate) use load::{log_disabled, off_the_runtime};
pub use operators::Completer;

use crate::instance::{cluster, commands, folder_watch, replay};
use crate::kernel::replay::RecordingRequest;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use crate::clock::{Clock, SharedClock, SystemClock};
use crate::config::Config;
use crate::model::access::Access;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use front::Front;

use crate::plugin::host::{Host, NativePlugin};

use crate::instance::admin;
use crate::instance::health::{Health, Probe};
use crate::instance::metrics::Metrics;
use crate::instance::world_providers::WorldProviders;
use crate::model::{EdgeEvents, EdgeLink};

/// Slack on top of one tick and the hard deadline for the edge's wait.
const STATUS_SLACK: Duration = Duration::from_millis(30);

/// A running instance.
pub struct Instance {
    addr: SocketAddr,
    shutdown: CancellationToken,
    /// Moves the players of a game instance away before it stops.
    drain: cluster::Drain,
    /// Whether the link to the service instance is up.
    service: tokio::sync::watch::Receiver<bool>,
    /// The writes that wait for the service instance.
    outbox: Option<cluster::Outbox>,
    /// The players held there and the link, which end last.
    service_end: cluster::ServiceEnd,
    tasks: TaskTracker,
    accept: JoinHandle<()>,
    host: Host,
    admin: admin::Admin,
    metrics: Metrics,
    health: Option<Health>,
    console: EdgeLink,
    clock: Arc<dyn Clock>,
}

/// The channels between the edge and the kernel. The edge waits for one tick,
/// the hard deadline and a little slack, then answers with its defaults
/// ([ADR-0027](../../docs/adr/ADR-0027-tick-loop-and-channels.md)).
fn channel(config: &Config, metrics: &Metrics, clock: &Arc<dyn Clock>) -> (EdgeLink, EdgeEvents) {
    let wait = config.tick_length + longest_call(config) + STATUS_SLACK;
    let (link, events) =
        crate::model::edge_channel_on(SharedClock(Arc::clone(clock)), 4096, 256, wait);
    (link.measured(metrics.instruments()), events)
}

/// The access lists, whose bans `clock` times.
fn lists(config: &Config, clock: &Arc<dyn Clock>) -> anyhow::Result<Arc<Access>> {
    let access = commands::access(config)?;
    Ok(Arc::new(access.with_clock(SharedClock(Arc::clone(clock)))))
}

impl Instance {
    /// Binds the listener and starts accepting connections.
    ///
    /// # Errors
    ///
    /// Fails if the favicon is invalid or the address cannot be bound.
    pub async fn start(config: &Config) -> anyhow::Result<Self> {
        Self::start_with(config, Vec::new()).await
    }

    /// Like [`Instance::start`], with native plugins that start next to
    /// the plugins of the plugin directory.
    ///
    /// # Errors
    ///
    /// As `start`, and if the plugins cannot start: see [`crate::plugin::host::BootError`].
    pub async fn start_with(
        config: &Config,
        natives: Vec<Box<dyn NativePlugin>>,
    ) -> anyhow::Result<Self> {
        Self::start_recorded(config, natives, replay::request(config)?).await
    }

    /// Like [`Instance::start_with`], recording the ticks to `recording`
    /// instead of the file of the `[replay]` table. A test harness records in
    /// memory with this.
    ///
    /// # Errors
    ///
    /// As `start_with`.
    pub async fn start_recorded(
        config: &Config,
        natives: Vec<Box<dyn NativePlugin>>,
        recording: Option<RecordingRequest>,
    ) -> anyhow::Result<Self> {
        Self::start_full(config, natives, recording, &WorldProviders::default()).await
    }

    /// Like [`Instance::start_recorded`], with the world providers that
    /// worlds can name in `generator`, `storage` and `lighting`.
    ///
    /// # Errors
    ///
    /// As `start_recorded`, and if a world names a provider that is not in `providers`.
    pub async fn start_full(
        config: &Config,
        natives: Vec<Box<dyn NativePlugin>>,
        recording: Option<RecordingRequest>,
        providers: &WorldProviders,
    ) -> anyhow::Result<Self> {
        let clock = Arc::new(SystemClock);
        Self::start_on(config, natives, recording, providers, clock).await
    }

    /// Like [`Instance::start_full`], reading the time from `clock`. A test passes a
    /// [`crate::clock::ManualClock`].
    ///
    /// # Errors
    ///
    /// As `start_full`.
    pub async fn start_on(
        config: &Config,
        natives: Vec<Box<dyn NativePlugin>>,
        recording: Option<RecordingRequest>,
        providers: &WorldProviders,
        clock: Arc<dyn Clock>,
    ) -> anyhow::Result<Self> {
        cluster::refuse_without_worlds(config)?;
        // First, so that it answers that the instance is starting.
        let health = Health::start(config, Arc::clone(&clock))?;
        let mut metrics = Metrics::prepare(config)?;
        let front = Front::prepare(config, &metrics, &clock)?;
        let access = lists(config, &clock)?;
        let service = cluster::ServiceLink::prepare(config, &access, Arc::clone(&clock)).await?;
        let (shutdown, tasks) = (CancellationToken::new(), TaskTracker::new());
        // Bound before the kernel starts, so that a taken port stops the start.
        let mut listeners = admin::listen(config, Arc::clone(&clock)).await?;
        let (link, events) = channel(config, &metrics, &clock);
        // Before the worlds load, as vanilla.
        let front_instance = !matches!(config.cluster, crate::config::Cluster::Game { .. });
        let notices = access.notices().clone();
        let management = listeners.serve_management(link.clone(), notices, front_instance);
        let (calls, relay) = cluster::Calls::new(link.clone());
        let start = load::Start {
            config,
            calls,
            natives,
            recording,
            providers,
            access: Arc::clone(&access),
            outbox: service.outbox(),
            chat: service.chat(),
            clock: Arc::clone(&clock),
        };
        let load::Loaded {
            host,
            worlds,
            blocks,
            spawns,
            tags,
            registries,
            players,
        } = off_the_runtime(|| load::load(start, &link, events))?;
        log_disabled(&host);
        metrics.of_worlds(&host.stats());
        let console = link.clone();
        tasks.spawn(watch(config, &host, link.clone(), shutdown.clone()));
        let drain = cluster::Drain::default();
        let parts = Parts {
            link,
            worlds,
            blocks,
            access,
            spawns,
            tags,
            registries: &registries,
            players: players.clone(),
            clock: Arc::clone(&clock),
        };
        let Listening {
            addr,
            accept,
            query,
        } = front
            .open(config, parts, &shutdown, (&tasks, &drain))
            .await?;
        let outbox = service.outbox();
        let (service, service_end) = service.start(players, relay, console.clone());
        if !front_instance {
            let linked = service.clone();
            metrics.of_links(move || usize::from(*linked.borrow()));
        }
        management.started();
        let admin = listeners.serve(console.clone(), management, &mut metrics, query);
        if let Some(health) = &health {
            health.started(Probe::Ticks(host.stats()));
        }
        Ok(Self {
            health,
            addr,
            shutdown,
            drain,
            service,
            outbox,
            service_end,
            tasks,
            accept,
            host,
            admin,
            metrics,
            console,
            clock,
        })
    }
}

/// Watches the plugin folder for what a save writes there.
fn watch(
    config: &Config,
    host: &Host,
    link: EdgeLink,
    stop: CancellationToken,
) -> impl Future<Output = ()> + Send + use<> {
    folder_watch::start(&config.plugins.dir, host.worlds(), link, stop)
}
