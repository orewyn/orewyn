//! Starting the plugins and the kernel.

use std::collections::BTreeMap;
use std::sync::Arc;

use loam_config::{PluginLimits, PluginSettings};
use loam_kernel::{Kernel, KernelConfig, KernelParts, KernelStats, SharedHandles};
use loam_model::EdgeEvents;
use loam_plugin::{Manifest, PluginId};

use crate::discover::discover;
use crate::engine::HostEngine;
use crate::error::BootError;
use crate::load::{Origin, Sources, load};
use crate::native::NativeFoundation;
use crate::plan::{initial_off, plan};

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
    kernel: Kernel,
    registry: Arc<loam_kernel::Registry>,
    report: LoadReport,
    // Dropped after the kernel: the epoch thread stops with the engine.
    _engine: HostEngine,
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
        natives: Vec<Box<dyn NativeFoundation>>,
        events: EdgeEvents,
        tick: std::time::Duration,
    ) -> Result<Self, BootError> {
        let packages = discover(&settings.dir)?;
        let mut manifests: Vec<Manifest> = Vec::new();
        let mut origins = BTreeMap::new();
        for (n, p) in packages.iter().enumerate() {
            for m in &p.manifests {
                origins.insert(m.id.clone(), Origin::Wasm(n));
                manifests.push(m.clone());
            }
        }
        let mut native_map: BTreeMap<PluginId, Box<dyn NativeFoundation>> = BTreeMap::new();
        for n in natives {
            let m = Manifest::parse(n.manifest()).map_err(|source| BootError::Manifest {
                file: "a native foundation".to_owned(),
                source,
            })?;
            origins.insert(m.id.clone(), Origin::Native);
            native_map.insert(m.id.clone(), n);
            manifests.push(m);
        }
        let off = initial_off(&manifests, settings)?;
        let graph = plan(&manifests, &off)?;
        let engine = HostEngine::new(&limits, graph.enabled.len())
            .map_err(|e| BootError::Engine(format!("{e:#}")))?;
        let handles = SharedHandles::new();
        let registry = Arc::new(loam_kernel::Registry::new(Arc::new(handles.clone())));
        let loaded = load(
            &graph,
            Sources {
                manifests: &manifests,
                origins: &origins,
                packages: &packages,
                natives: native_map,
            },
            &engine,
            limits,
            &registry,
        );
        let mut report = LoadReport::default();
        for d in &graph.disabled {
            report
                .disabled
                .push((d.plugin.to_string(), d.reason.clone()));
        }
        report.loaded = loaded.slots.iter().map(|s| s.id().to_string()).collect();
        for id in graph
            .enabled
            .iter()
            .filter(|i| !report.loaded.contains(&i.to_string()))
        {
            let why = loaded.failed.iter().find(|(f, _)| f == id).map_or_else(
                || "a plugin it needs did not start".to_owned(),
                |(_, r)| r.clone(),
            );
            report.disabled.push((id.to_string(), why));
        }
        for line in &report.loaded {
            tracing::info!(plugin = %line, "plugin started");
        }
        let kernel = Kernel::start(KernelParts {
            events,
            slots: loaded.slots,
            graph,
            registry: Arc::clone(&registry),
            handles,
            config: KernelConfig {
                tick,
                status_batch: 256,
                traps_before_disable: limits.traps_before_disable,
            },
        })
        .map_err(|e| BootError::Kernel(e.to_string()))?;
        Ok(Self {
            kernel,
            registry,
            report,
            _engine: engine,
        })
    }

    /// What loaded and what did not.
    #[must_use]
    pub const fn report(&self) -> &LoadReport {
        &self.report
    }

    /// The contract registry, for callers outside the plugins such as benchmarks.
    #[must_use]
    pub fn registry(&self) -> Arc<loam_kernel::Registry> {
        Arc::clone(&self.registry)
    }

    /// What the kernel reports: ticks and plugins disabled at run time.
    #[must_use]
    pub fn stats(&self) -> Arc<KernelStats> {
        self.kernel.stats()
    }

    /// Stops the kernel after its current tick.
    pub fn shutdown(self) {
        self.kernel.shutdown();
    }
}
