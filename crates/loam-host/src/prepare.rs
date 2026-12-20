//! Loading the plugins and building the kernel parts, for a running host and for a headless one.

use std::collections::BTreeMap;
use std::sync::Arc;

use loam_config::{PluginLimits, PluginSettings};
use loam_kernel::replay::Stepper;
use loam_kernel::{KernelConfig, KernelParts, SharedHandles, WorldLimits, Worlds};
use loam_model::{EdgeEvents, WorldSet};
use loam_plugin::{Manifest, PluginId};

use crate::discover::discover;
use crate::engine::HostEngine;
use crate::error::BootError;
use crate::events::PipelineSettings;
use crate::host::LoadReport;
use crate::load::{Origin, Sources, load};
use crate::native::NativeFoundation;
use crate::placement;
use crate::plan::{initial_off, plan};

/// What `start` and `headless` keep besides the kernel parts.
pub(crate) struct Prepared {
    pub(crate) registry: Arc<loam_kernel::Registry>,
    pub(crate) report: LoadReport,
    pub(crate) engine: HostEngine,
    pub(crate) packages: BTreeMap<String, u64>,
}

/// A kernel with no thread, for replays.
pub struct Headless {
    /// Runs one tick for each call.
    pub stepper: Stepper,
    /// Feeds recorded inputs to the stepper.
    pub link: loam_model::EdgeLink,
    /// The digest of each plugin package, by file name.
    pub packages: BTreeMap<String, u64>,
    /// What loaded and what did not.
    pub report: LoadReport,
    pub(crate) _engine: HostEngine,
}

/// Loads the plugins and builds the kernel parts.
pub(crate) fn prepare(
    settings: &PluginSettings,
    limits: PluginLimits,
    world_set: &WorldSet,
    natives: Vec<Box<dyn NativeFoundation>>,
    events: EdgeEvents,
    tick: std::time::Duration,
    pipeline: &PipelineSettings<'_>,
) -> Result<(KernelParts, Prepared), BootError> {
    let packages = discover(&settings.dir)?;
    let (manifests, origins, native_map) = collect(&packages, natives)?;
    let off = initial_off(&manifests, settings)?;
    let (graph, conflicts) = plan(&manifests, &off, settings, pipeline.events)?;
    for w in &conflicts.warnings {
        tracing::warn!("{w}");
    }
    if !conflicts.errors.is_empty() {
        tracing::error!("{conflicts}");
        return Err(BootError::Conflicts(conflicts));
    }
    let placements = placement::decide(&manifests, &graph.enabled, settings, world_set)?;
    let world_scoped = placements
        .values()
        .filter(|p| p.scope == loam_plugin::Scope::World)
        .count();
    let world_copies = (world_set.max * world_scoped).min(limits.max_copies as usize);
    let engine = HostEngine::new(
        &limits,
        graph.enabled.len().saturating_sub(world_scoped) + world_copies,
        &settings.cache_dir,
    )
    .map_err(|e| BootError::Engine(format!("{e:#}")))?;
    let handles = SharedHandles::new();
    let worlds = Arc::new(worlds_for(&handles, world_set, &limits));
    let registry = Arc::new(loam_kernel::Registry::new(Arc::new(handles.clone())));
    let loaded = load(
        &graph,
        Sources {
            manifests: &manifests,
            origins: &origins,
            packages: &packages,
            natives: native_map,
            placements: &placements,
            worlds: Arc::clone(&worlds),
            max_rounds: pipeline.regions.max_call_rounds,
        },
        &engine,
        limits,
        &registry,
    );
    let report = report_of(&graph, &loaded);
    let parts = KernelParts {
        events,
        slots: loaded.slots,
        world_plugins: loaded.world_plugins,
        worlds,
        world_set: world_set.clone(),
        graph,
        registry: Arc::clone(&registry),
        handles,
        config: KernelConfig {
            tick,
            status_batch: 256,
            traps_before_disable: limits.traps_before_disable,
            max_copies: limits.max_copies as usize,
            max_players: pipeline.max_players,
            merge_buffer: pipeline.regions.merge_buffer_sections,
            split_delay: pipeline.regions.split_delay_ticks,
            simulation_distance: pipeline.regions.simulation_distance_chunks,
            workers: pipeline.regions.workers as usize,
            max_call_rounds: pipeline.regions.max_call_rounds,
        },
        events_settings: crate::events::kernel_settings(settings, pipeline.events)?,
        recording: None,
    };
    let digests = packages
        .iter()
        .map(|p| (p.file.clone(), loam_model::hash_bytes(&p.bytes)))
        .collect();
    Ok((
        parts,
        Prepared {
            registry,
            report,
            engine,
            packages: digests,
        },
    ))
}

type Collected = (
    Vec<Manifest>,
    BTreeMap<PluginId, Origin>,
    BTreeMap<PluginId, Box<dyn NativeFoundation>>,
);

/// The manifests of the packages and of the native foundations, and where each comes from.
pub(crate) fn collect(
    packages: &[crate::discover::Package],
    natives: Vec<Box<dyn NativeFoundation>>,
) -> Result<Collected, BootError> {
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
    Ok((manifests, origins, native_map))
}

fn worlds_for(handles: &SharedHandles, world_set: &WorldSet, limits: &PluginLimits) -> Worlds {
    Worlds::new(
        handles.clone(),
        world_set.default.clone(),
        WorldLimits {
            max_worlds: world_set.max,
            bus_payload: limits.bus_payload_bytes as usize,
            bus_per_tick: limits.bus_messages_per_tick,
        },
    )
}

fn report_of(graph: &loam_plugin::Resolved, loaded: &crate::load::Loaded) -> LoadReport {
    let mut report = LoadReport::default();
    for d in &graph.disabled {
        report
            .disabled
            .push((d.plugin.to_string(), d.reason.clone()));
    }
    report.loaded = loaded
        .slots
        .iter()
        .map(|s| s.id().to_string())
        .chain(
            loaded
                .world_plugins
                .iter()
                .map(|w| w.manifest.id.to_string()),
        )
        .collect();
    report.loaded.sort();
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
    report
}
