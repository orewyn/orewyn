//! Starting and stopping an instance.

mod accept;
mod operators;
pub use operators::Completer;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use orewyn_config::Config;
use orewyn_edge::EdgeContext;
use orewyn_net::{ConnectionConfig, Listener};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use orewyn_host::{Host, LoadReport, NativeFoundation, PipelineSettings};

use crate::world_providers::{self, WorldProviders};
use crate::{admin, favicon, vanilla};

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
    console: orewyn_model::EdgeLink,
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
    /// As `start`, and if the plugins cannot start: see [`orewyn_host::BootError`].
    pub async fn start_with(
        config: &Config,
        natives: Vec<Box<dyn NativeFoundation>>,
    ) -> anyhow::Result<Self> {
        Self::start_recorded(config, natives, crate::replay::request(config)?).await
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
        recording: Option<orewyn_kernel::replay::RecordingRequest>,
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
        recording: Option<orewyn_kernel::replay::RecordingRequest>,
        providers: &WorldProviders,
    ) -> anyhow::Result<Self> {
        let favicon = config.favicon.as_deref().map(favicon::load).transpose()?;
        let registries = vanilla::load(&config.data_dir)?;
        let access = Arc::new(crate::commands::access(config)?);
        let shutdown = CancellationToken::new();
        // Bound before the kernel starts, so that a taken port stops the start.
        let admin = admin::listen(config).await?;
        let auth = crate::settings::auth(config)?;
        // The edge waits for one tick, the hard deadline and a little slack,
        // then answers with its defaults ([ADR 0029](../../docs/adr/0029-tick-loop-and-channels.md)).
        let status_wait = TICK + longest_call(config) + STATUS_SLACK;
        let (link, events) = orewyn_model::edge_channel(4096, 256, status_wait);
        let items = Arc::new(vanilla::items(&config.data_dir)?);
        let chunked = world_providers::chunked(config, &registries, providers, TICK, None)?;
        let recording = crate::replay::record::with_seeds(recording, &chunked.seeds);
        let worlds = crate::settings::with_spawns(crate::settings::world_set(config), &chunked);
        let mut commands = crate::commands::env(config, Arc::clone(&access));
        commands.seeds = chunked.seeds;
        let spawns = commands.spawns.clone();
        let services = crate::settings::services(config, &link)?;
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
                players: crate::player_store::settings(config, chunked.physics, &items)?,
                items: Arc::clone(&items),
                loot: Some(vanilla::loot(&config.data_dir)),
                services,
            },
        )?;
        for (plugin, why) in &host.report().disabled {
            tracing::info!(%plugin, "plugin is off: {why}");
        }
        let console = link.clone();
        let ctx = Arc::new(EdgeContext::new(
            crate::settings::edge_settings(
                config,
                favicon,
                worlds,
                Some(chunked.blocks),
                access,
                spawns,
                vanilla::player_type(&config.data_dir)?,
            ),
            auth,
            link,
            random_uuid()?,
            &registries,
            shutdown.clone(),
        )?);
        let limits = crate::settings::limits(config);
        let listener = Listener::bind(config.bind, limits, ConnectionConfig::default())
            .await
            .with_context(|| format!("binding {}", config.bind))?;
        let addr = listener.local_addr()?;
        let tasks = TaskTracker::new();
        let accept = tokio::spawn(accept::run(listener, ctx, tasks.clone()));
        tracing::info!(%addr, "listening");
        let admin = admin.serve(console.clone(), host.stats());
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
    ) -> Result<orewyn_plugin::Report, orewyn_host::BootError> {
        Host::check_plugins(&config.plugins, &config.events, natives)
    }

    /// Spawns, moves or removes an entity that is no player, at the end of the running tick.
    pub fn entity(&self, op: orewyn_kernel::EntityOp) {
        self.host.entity(op);
    }

    /// What loaded and what did not.
    #[must_use]
    pub fn load_report(&self) -> &LoadReport {
        self.host.report()
    }

    /// The kernel's counters, such as plugins disabled at run time.
    #[must_use]
    pub fn kernel_stats(&self) -> Arc<orewyn_kernel::KernelStats> {
        self.host.stats()
    }

    /// The bound address.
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

/// A random version 4 UUID for the instance's session ID.
/// The longest that the config lets one plugin call take.
fn longest_call(config: &Config) -> Duration {
    // ponytail: a plugin that a reload adds after a start with no `raise-limits` keeps the
    // shorter wait, so a slow status answer of it gets the defaults. Make the wait follow the
    // live plugins if one needs it.
    let hard = config.plugin_limits.hard_deadline;
    if config.plugins.raised.is_empty() {
        hard
    } else {
        hard.max(Duration::from_millis(orewyn_plugin::MAX_HARD_DEADLINE_MS))
    }
}

fn random_uuid() -> anyhow::Result<uuid::Uuid> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("no randomness: {e}"))?;
    Ok(uuid::Builder::from_random_bytes(bytes).into_uuid())
}
