//! Starting and stopping an instance.

mod front;
mod operators;
#[cfg(feature = "java")]
pub(crate) use front::random_uuid;
pub(crate) use front::{Listening, Parts, QueryServer};
pub use operators::Completer;

use crate::instance::{cluster, commands, player_store, replay, settings};
use crate::kernel::replay::RecordingRequest;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use crate::config::Config;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use front::{Front, longest_call};

use crate::plugin::host::{Host, LoadReport, NativeFoundation, PipelineSettings};

use crate::instance::world_providers::{self, WorldProviders};
use crate::instance::{admin, facts, vanilla};

/// The kernel tick: 20 TPS.
pub(crate) const TICK: Duration = Duration::from_millis(50);

/// Slack on top of one tick and the hard deadline for the edge's wait.
const STATUS_SLACK: Duration = Duration::from_millis(30);

/// How long shutdown waits for connections to end.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

/// A running instance.
pub struct Instance {
    addr: SocketAddr,
    shutdown: CancellationToken,
    tasks: TaskTracker,
    accept: JoinHandle<()>,
    host: Host,
    admin: admin::Admin,
    console: crate::model::EdgeLink,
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

    /// Like [`Instance::start_recorded`], with the providers of the world engine contracts that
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
        cluster::refuse_proxy(config)?;
        let front = Front::prepare(config)?;
        let registries = vanilla::load(&config.data_dir)?;
        let access = Arc::new(commands::access(config)?);
        let notices = access.notices().clone();
        let shutdown = CancellationToken::new();
        // Bound before the kernel starts, so that a taken port stops the start.
        let admin = admin::listen(config).await?;
        // The edge waits for one tick, the hard deadline and a little slack,
        // then answers with its defaults ([ADR 0029](../../docs/adr/0029-tick-loop-and-channels.md)).
        let (link, events) =
            crate::model::edge_channel(4096, 256, TICK + longest_call(config) + STATUS_SLACK);
        let items = Arc::new(vanilla::items(&config.data_dir)?);
        let chunked = world_providers::chunked(config, &registries, providers, TICK, None)?;
        let recording = replay::record::with_seeds(recording, &chunked.seeds);
        let worlds = settings::with_spawns(settings::world_set(config), &chunked);
        let mut commands = commands::env(config, Arc::clone(&access));
        commands.directory = super::directory::of(config)?;
        commands.seeds = chunked.seeds;
        commands.dialogs = commands::dialogs(&registries);
        let biomes = world_providers::biome_registry(&registries);
        commands.biomes = (0..u32::try_from(biomes.len()).unwrap_or(0))
            .filter_map(|id| biomes.name(id).map(str::to_owned))
            .collect();
        let spawns = commands.spawns.clone();
        let services = settings::services(config, &link)?;
        let players = player_store::settings(config, chunked.physics, &items)?;
        let facts = facts::facts(&config.data_dir, &players.items);
        let host = Host::start(
            &config.plugins,
            config.plugin_limits,
            &worlds,
            natives,
            events,
            TICK,
            PipelineSettings {
                max_players: config.max_players,
                events: &config.events,
                regions: config.regions,
                reload: config.reload,
                config_path: config.source.clone(),
                recording,
                chunk_worlds: chunked.worlds,
                templates: chunked.templates,
                generators: chunked.generators.into_values().collect(),
                commands,
                players,
                loot: Some(vanilla::loot(&config.data_dir)),
                path_report: vanilla::path_report(&config.data_dir),
                facts: Some(facts),
                services,
            },
        )?;
        log_disabled(&host);
        let console = link.clone();
        let tasks = TaskTracker::new();
        let parts = Parts {
            link,
            worlds,
            blocks: chunked.blocks,
            access,
            spawns,
            registries: &registries,
        };
        let Listening {
            addr,
            accept,
            query,
        } = front.open(config, parts, &shutdown, &tasks).await?;
        let admin = admin.serve(console.clone(), notices, host.stats(), query);
        Ok(Self {
            addr,
            shutdown,
            tasks,
            accept,
            host,
            admin,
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

    /// The bound address: the game port, or the link port of a game instance.
    #[must_use]
    pub const fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// Stops accepting, ends every connection, and waits for them to close.
    pub async fn shutdown(self) {
        tracing::info!("shutting down");
        self.admin.shutdown().await;
        self.shutdown.cancel();
        let _ = self.accept.await;
        self.tasks.close();
        if tokio::time::timeout(SHUTDOWN_GRACE, self.tasks.wait())
            .await
            .is_err()
        {
            tracing::warn!("some connections did not close within {SHUTDOWN_GRACE:?}");
        }
        self.host.shutdown();
    }
}

/// Says why each plugin that is off is off.
fn log_disabled(host: &Host) {
    for (plugin, why) in &host.report().disabled {
        tracing::info!(%plugin, "plugin is off: {why}");
    }
}
