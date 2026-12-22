//! Starting and stopping an instance.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use loam_auth::session::SessionService;
use loam_config::{Config, Mode};
use loam_edge::{Auth, EdgeContext};
use loam_net::{ConnectionConfig, Limits, Listener};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use loam_host::{Host, LoadReport, NativeFoundation, PipelineSettings};

use crate::world_providers::{self, WorldProviders};
use crate::{favicon, vanilla};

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
    console: loam_model::EdgeLink,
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
    /// As `start`, and if the plugins cannot start: see [`loam_host::BootError`].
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
        recording: Option<loam_kernel::replay::RecordingRequest>,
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
        recording: Option<loam_kernel::replay::RecordingRequest>,
        providers: &WorldProviders,
    ) -> anyhow::Result<Self> {
        let favicon = config.favicon.as_deref().map(favicon::load).transpose()?;
        let registries = vanilla::load(&config.data_dir)?;
        let access = Arc::new(crate::commands::access(config)?);
        let shutdown = CancellationToken::new();
        let auth = match config.mode {
            Mode::Online => Auth::Online(Arc::new(SessionService::new(
                &config.services_discovery_url,
                config.session_timeout,
            )?)),
            Mode::Offline => {
                tracing::warn!(
                    "offline mode: players are not checked; use it only for development"
                );
                Auth::Offline
            }
        };
        // The edge waits for one tick, the hard deadline and a little slack,
        // then answers with its defaults ([ADR 0029](../../docs/adr/0029-tick-loop-and-channels.md)).
        let status_wait = TICK + config.plugin_limits.hard_deadline + STATUS_SLACK;
        let (link, events) = loam_model::edge_channel(4096, 256, status_wait);
        let chunked = world_providers::chunked(config, &registries, providers, TICK)?;
        let worlds = crate::settings::with_spawns(crate::settings::world_set(config), &chunked);
        let mut commands = crate::commands::env(config, Arc::clone(&access));
        commands.seeds = chunked.seeds;
        let spawns = commands.spawns.clone();
        let host = Host::start(
            &config.plugins,
            config.plugin_limits,
            &worlds,
            natives,
            events,
            TICK,
            PipelineSettings {
                max_players: config.max_players,
                game_mode: config.game_mode,
                events: &config.events,
                regions: config.regions,
                reload: config.reload,
                config_path: config.source.clone(),
                recording,
                chunk_worlds: chunked.worlds,
                generators: chunked.generators.into_values().collect(),
                commands,
                items: Arc::new(vanilla::items(&config.data_dir)?),
            },
        )?;
        for (plugin, why) in &host.report().disabled {
            tracing::info!(%plugin, "plugin is off: {why}");
        }
        let console = link.clone();
        let ctx = Arc::new(EdgeContext::new(
            crate::settings::edge_settings(config, favicon, worlds, chunked.blocks, access, spawns),
            auth,
            link,
            random_uuid()?,
            &registries,
            shutdown.clone(),
        )?);
        let limits = Limits {
            max_connections: config.max_connections,
            max_per_address: config.max_connections_per_address,
        };
        let listener = Listener::bind(config.bind, limits, ConnectionConfig::default())
            .await
            .with_context(|| format!("binding {}", config.bind))?;
        let addr = listener.local_addr()?;
        let tasks = TaskTracker::new();
        let accept = tokio::spawn(accept_loop(listener, ctx, tasks.clone()));
        tracing::info!(%addr, "listening");
        Ok(Self {
            addr,
            shutdown,
            tasks,
            accept,
            host,
            console,
        })
    }

    /// Runs a command line at operator level 4, as standard input does.
    pub fn command(&self, line: &str) {
        self.console.console(line.to_owned());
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
    ) -> Result<loam_plugin::Report, loam_host::BootError> {
        Host::check_plugins(&config.plugins, &config.events, natives)
    }

    /// What loaded and what did not.
    #[must_use]
    pub fn load_report(&self) -> &LoadReport {
        self.host.report()
    }

    /// The kernel's counters, such as plugins disabled at run time.
    #[must_use]
    pub fn kernel_stats(&self) -> Arc<loam_kernel::KernelStats> {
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

async fn accept_loop(listener: Listener, ctx: Arc<EdgeContext>, tasks: TaskTracker) {
    loop {
        let accepted = tokio::select! {
            a = listener.accept() => a,
            () = ctx.shutdown.cancelled() => return,
        };
        match accepted {
            Ok((conn, permit, admission)) => {
                let ctx = Arc::clone(&ctx);
                tasks.spawn(async move {
                    loam_edge::serve(conn, admission, ctx).await;
                    drop(permit);
                });
            }
            Err(e) => {
                // Accept fails on resource exhaustion (such as too many
                // open files); back off instead of spinning.
                tracing::warn!("accept failed: {e}");
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
    }
}

/// A random version 4 UUID for the instance's session ID.
fn random_uuid() -> anyhow::Result<uuid::Uuid> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("no randomness: {e}"))?;
    Ok(uuid::Builder::from_random_bytes(bytes).into_uuid())
}
