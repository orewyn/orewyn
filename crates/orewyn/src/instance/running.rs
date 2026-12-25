//! Starting and stopping an instance.

mod front;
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

use crate::config::Config;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use front::Front;

use crate::plugin::host::{Host, LoadReport, NativeFoundation};

use crate::instance::admin;
use crate::instance::metrics::Metrics;
use crate::instance::world_providers::WorldProviders;
use crate::model::{EdgeEvents, EdgeLink};

/// The kernel tick: 20 TPS.
pub(crate) const TICK: Duration = Duration::from_millis(50);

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
    console: EdgeLink,
}

/// The channels between the edge and the kernel. The edge waits for one tick,
/// the hard deadline and a little slack, then answers with its defaults
/// ([ADR 0029](../../docs/adr/0029-tick-loop-and-channels.md)).
fn channel(config: &Config, metrics: &Metrics) -> (EdgeLink, EdgeEvents) {
    let wait = TICK + longest_call(config) + STATUS_SLACK;
    let (link, events) = crate::model::edge_channel(4096, 256, wait);
    (link.measured(metrics.instruments()), events)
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

    /// Like [`Instance::start`], with native foundations that start next to
    /// the plugins of the plugin directory.
    ///
    /// # Errors
    ///
    /// As `start`, and if the plugins cannot start: see [`crate::plugin::host::BootError`].
    pub async fn start_with(
        config: &Config,
        natives: Vec<Box<dyn NativeFoundation>>,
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
        natives: Vec<Box<dyn NativeFoundation>>,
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
        natives: Vec<Box<dyn NativeFoundation>>,
        recording: Option<RecordingRequest>,
        providers: &WorldProviders,
    ) -> anyhow::Result<Self> {
        cluster::refuse_without_worlds(config)?;
        let mut metrics = Metrics::prepare(config)?;
        let front = Front::prepare(config, &metrics)?;
        let access = Arc::new(commands::access(config)?);
        let service = cluster::ServiceLink::prepare(config, &access).await?;
        let (shutdown, tasks) = (CancellationToken::new(), TaskTracker::new());
        // Bound before the kernel starts, so that a taken port stops the start.
        let mut listeners = admin::listen(config).await?;
        let (link, events) = channel(config, &metrics);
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
        };
        let load::Loaded {
            host,
            worlds,
            blocks,
            spawns,
            registries,
            players,
        } = off_the_runtime(|| load::load(start, &link, events))?;
        log_disabled(&host);
        metrics.of_worlds(&host.stats());
        let console = link.clone();
        tasks.spawn(folder_watch::start(
            &config.plugins.dir,
            host.worlds(),
            link.clone(),
            shutdown.clone(),
        ));
        let drain = cluster::Drain::default();
        let parts = Parts {
            link,
            worlds,
            blocks,
            access,
            spawns,
            registries: &registries,
            players: players.clone(),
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
        Ok(Self {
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
        })
    }

    /// Runs the checks of the start that need no port: the dependency graph
    /// and the conflict report. The report lists every conflict at once.
    ///
    /// # Errors
    ///
    /// A problem that would stop the start, other than an event conflict.
    pub fn check_plugins(
        config: &Config,
        natives: Vec<Box<dyn NativeFoundation>>,
    ) -> Result<crate::plugin::Report, crate::plugin::host::BootError> {
        Host::check_plugins(&config.plugins, &config.events, natives)
    }

    /// Spawns, moves or removes an entity that is no player, at the end of the running tick.
    pub fn entity(&self, op: crate::kernel::EntityOp) {
        self.host.entity(op);
    }

    /// What loaded and what did not.
    #[must_use]
    pub fn load_report(&self) -> &LoadReport {
        self.host.report()
    }

    /// The kernel's counters, such as plugins disabled at run time.
    #[must_use]
    pub fn kernel_stats(&self) -> Arc<crate::kernel::KernelStats> {
        self.host.stats()
    }

    /// How many players have reached play, also while the tick loop holds.
    #[cfg(feature = "harness")]
    #[must_use]
    pub(crate) fn joins_queued(&self) -> u64 {
        self.console.joins_queued()
    }

    /// The bound address: the game port, or the link port of a game instance.
    #[must_use]
    pub const fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// Whether this game instance is linked to the service instance of
    /// `cluster.service`, and every change. Always `false` without one.
    #[must_use]
    pub fn service_linked(&self) -> tokio::sync::watch::Receiver<bool> {
        self.service.clone()
    }

    /// Where a game instance writes to the service instance of
    /// `cluster.service`; `None` without one.
    #[must_use]
    pub fn outbox(&self) -> Option<cluster::Outbox> {
        self.outbox.clone()
    }
}
