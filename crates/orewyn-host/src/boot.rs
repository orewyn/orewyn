//! Starting the plugins and the kernel.

use std::sync::Arc;

use crate::config::{PluginLimits, PluginSettings};
use crate::kernel::replay::Stepper;
use crate::kernel::{Kernel, KernelParts, KernelStats};
use crate::model::{EdgeEvents, WorldSet};

use crate::plugin::host::collect::collect;
use crate::plugin::host::discover::discover;
use crate::plugin::host::engine::HostEngine;
use crate::plugin::host::error::BootError;
use crate::plugin::host::events::PipelineSettings;
use crate::plugin::host::native::NativePlugin;
use crate::plugin::host::plan::{initial_off, plan};
use crate::plugin::host::prepare::{Headless, Prepared, prepare};

/// What started and what did not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadReport {
    /// The plugins that run, in plugin-ID order.
    pub loaded: Vec<String>,
    /// The plugins that do not, with the reason.
    pub disabled: Vec<(String, String)>,
}

/// The kernel and the plugins it runs.
pub struct Host {
    // Stops before the kernel: the watcher sends reload sets to it.
    reloader: Option<crate::plugin::host::reload::Reloader>,
    kernel: Kernel,
    registry: Arc<crate::kernel::Registry>,
    report: LoadReport,
    // Dropped after the kernel: the epoch thread stops with the engine.
    _engine: Arc<HostEngine>,
}

/// Builds the kernel parts and gives them the generators, worlds and templates of `pipeline`.
fn connected(
    settings: &PluginSettings,
    limits: PluginLimits,
    world_set: &WorldSet,
    natives: Vec<Box<dyn NativePlugin>>,
    events: EdgeEvents,
    tick: std::time::Duration,
    pipeline: &mut PipelineSettings<'_>,
) -> Result<(KernelParts, Prepared), BootError> {
    let (mut parts, prepared) =
        prepare(settings, limits, world_set, natives, events, tick, pipeline)?;
    let spawns = crate::plugin::host::wasm_generator::bind_all(
        &pipeline.generators,
        &prepared.registry,
        &parts.handles,
    )?;
    parts.publish_running();
    for (mobs, world) in &pipeline.mobs {
        mobs.bind(&prepared.registry, &parts.handles, world)?;
    }
    parts.chunk_worlds = std::mem::take(&mut pipeline.chunk_worlds);
    crate::plugin::host::wasm_generator::prepare_worlds(&mut parts, &spawns)?;
    parts.templates = std::mem::take(&mut pipeline.templates);
    crate::plugin::host::preload::load_mob_paths(
        parts.chunk_worlds.values(),
        pipeline.paths.as_ref(),
        &parts.worlds,
    );
    Ok((parts, prepared))
}

impl Host {
    /// Loads the plugins and starts the tick loop.
    ///
    /// # Errors
    ///
    /// A problem that stops the instance from starting: an unreadable
    /// package, two providers of an exclusive contract, a missing contract,
    /// a cycle, or two plugins that set the same field. A plugin that only
    /// fails to load is left out and logged.
    pub fn start(
        settings: &PluginSettings,
        limits: PluginLimits,
        world_set: &WorldSet,
        natives: Vec<Box<dyn NativePlugin>>,
        events: EdgeEvents,
        tick: std::time::Duration,
        mut pipeline: PipelineSettings<'_>,
    ) -> Result<Self, BootError> {
        let recording = pipeline.recording.take();
        let (mut parts, mut prepared) = connected(
            settings,
            limits,
            world_set,
            natives,
            events,
            tick,
            &mut pipeline,
        )?;
        parts.recording = recording
            .map(|r| r.open(&prepared.packages))
            .transpose()
            .map_err(|e| BootError::Kernel(format!("cannot start the recording: {e}")))?;
        let kernel = Kernel::start(parts).map_err(|e| BootError::Kernel(e.to_string()))?;
        let reloader = match prepared.reload.take() {
            Some((ctx, live)) if ctx.settings.enabled => Some(
                crate::plugin::host::reload::Reloader::spawn(ctx, live)
                    .map_err(|e| BootError::Kernel(format!("the reload thread: {e}")))?,
            ),
            _ => None,
        };
        Ok(Self {
            reloader,
            kernel,
            registry: prepared.registry,
            report: prepared.report,
            _engine: prepared.engine,
        })
    }

    /// Loads the plugins and builds a kernel that the caller drives tick by
    /// tick, for a replay. Starts no thread. The returned link feeds it.
    ///
    /// # Errors
    ///
    /// As [`Host::start`].
    pub fn headless(
        settings: &PluginSettings,
        limits: PluginLimits,
        world_set: &WorldSet,
        natives: Vec<Box<dyn NativePlugin>>,
        mut pipeline: PipelineSettings<'_>,
        full: bool,
    ) -> Result<Headless, BootError> {
        let (link, events) =
            crate::model::edge_channel(4096, 256, std::time::Duration::from_secs(1));
        let tick = std::time::Duration::from_millis(50);
        let (mut parts, mut prepared) = connected(
            settings,
            limits,
            world_set,
            natives,
            events,
            tick,
            &mut pipeline,
        )?;
        // A replay has no clock to measure the budget against.
        parts.config.reload_budget = None;
        // And no clock to wait by: its plugins run in step with the tick.
        parts.config.call_deadline = None;
        let reload = prepared.reload.take();
        Ok(Headless {
            reload,
            stepper: Stepper::new(parts, full),
            link,
            packages: prepared.packages,
            report: prepared.report,
            _engine: prepared.engine,
        })
    }

    /// Finds the plugins and runs every check of the start except loading
    /// them: the dependency graph and the conflict report. Binds nothing.
    ///
    /// # Errors
    ///
    /// A problem that would stop the start, other than an event conflict.
    pub fn check_plugins(
        settings: &PluginSettings,
        events: &crate::config::EventSettings,
        natives: Vec<Box<dyn NativePlugin>>,
    ) -> Result<crate::plugin::Report, BootError> {
        let packages = discover(&settings.dir)?;
        let (manifests, _, _) = collect(&packages, natives)?;
        let off = initial_off(&manifests, settings)?;
        plan(&manifests, &off, settings, events).map(|(_, report)| report)
    }

    /// What loaded and what did not.
    #[must_use]
    pub const fn report(&self) -> &LoadReport {
        &self.report
    }

    /// The contract registry, for callers outside the plugins such as benchmarks.
    #[must_use]
    pub fn registry(&self) -> Arc<crate::kernel::Registry> {
        Arc::clone(&self.registry)
    }

    /// Changes an entity that is no player, at the end of the running tick.
    pub fn entity(&self, op: crate::kernel::EntityOp) {
        self.kernel.entity(op);
    }

    /// The worlds that the plugins see, for the host and for benchmarks.
    #[must_use]
    pub fn worlds(&self) -> Arc<crate::kernel::Worlds> {
        Arc::clone(&self.kernel.worlds)
    }

    /// What the kernel reports: ticks and plugins disabled at run time.
    #[must_use]
    pub fn stats(&self) -> Arc<KernelStats> {
        self.kernel.stats()
    }

    /// Stops the kernel after its current tick.
    pub fn shutdown(mut self) {
        self.reloader.take();
        self.kernel.shutdown();
    }
}
