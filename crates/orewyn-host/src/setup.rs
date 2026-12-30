//! Pieces of the start that `prepare` puts together: the plan, the engine,
//! the kernel config and what the reload watcher knows.

use orewyn_model::clock::SharedClock;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::config::{PluginLimits, PluginSettings};
use crate::kernel::{KernelConfig, Worlds};
use crate::plugin::PluginId;

use crate::plugin::host::engine::HostEngine;
use crate::plugin::host::error::BootError;
use crate::plugin::host::events::PipelineSettings;
use crate::plugin::host::plan::plan;

#[allow(
    clippy::too_many_arguments,
    reason = "one argument for each field of the reload context"
)]
pub(crate) fn reload_context(
    engine: &Arc<HostEngine>,
    registry: &Arc<crate::kernel::Registry>,
    worlds: Arc<Worlds>,
    limits: PluginLimits,
    pipeline: &PipelineSettings<'_>,
    tx: crate::kernel::reload::ReloadSender,
    initial: crate::plugin::host::reload::watch::Fingerprint,
) -> crate::plugin::host::reload::Context {
    crate::plugin::host::reload::Context {
        engine: Arc::clone(engine),
        registry: Arc::clone(registry),
        worlds,
        limits,
        services: Arc::clone(&pipeline.services),
        settings: pipeline.reload,
        config_path: pipeline.config_path.clone(),
        server_properties: pipeline.server_properties.clone(),
        events: pipeline.events.clone(),
        tx,
        initial,
    }
}

pub(crate) fn checked_plan(
    manifests: &[crate::plugin::Manifest],
    off: &BTreeMap<PluginId, String>,
    settings: &PluginSettings,
    pipeline: &PipelineSettings<'_>,
) -> Result<crate::plugin::Resolved, BootError> {
    let (graph, conflicts) = plan(manifests, off, settings, pipeline.events)?;
    for w in &conflicts.warnings {
        tracing::warn!("{w}");
    }
    if !conflicts.errors.is_empty() {
        tracing::error!("{conflicts}");
        return Err(BootError::Conflicts(conflicts));
    }
    Ok(graph)
}

pub(crate) fn make_engine(
    settings: &PluginSettings,
    graph: &crate::plugin::Resolved,
    spares: usize,
    time: SharedClock,
) -> Result<Arc<HostEngine>, BootError> {
    let copies = graph.enabled.len() + spares + crate::plugin::host::jobs::THREADS;
    let mut engine = HostEngine::new(copies, &settings.cache_dir)
        .map_err(|e| BootError::Engine(format!("{e:#}")))?;
    engine.time = time;
    Ok(Arc::new(engine))
}

pub(crate) fn kernel_config(
    settings: &PluginSettings,
    limits: PluginLimits,
    pipeline: &PipelineSettings<'_>,
    tick: std::time::Duration,
) -> KernelConfig {
    KernelConfig {
        // The plan has parsed the keys already, so this cannot fail.
        parts: crate::plugin::Parts::of(&settings.toggles).unwrap_or_default(),
        tick,
        status_batch: 256,
        plugin_threads: settings.threads,
        call_deadline: Some(limits.hard_deadline),
        traps_before_pause: limits.traps_before_pause,
        simulation_distance: pipeline.regions.simulation_distance_chunks,
        random_tick_speed: pipeline.regions.random_tick_speed,
        workers: pipeline.regions.workers as usize,
        generation_threads: pipeline.regions.generation_threads as usize,
        share_small_phases: pipeline.regions.share_small_phases,
        held_start: pipeline.regions.held_start,
        reload_budget: Some(pipeline.reload.budget),
        save_interval: pipeline.reload.save_interval_ticks,
        view_memory: (limits.view_memory_mib as usize) << 20,
    }
}

/// What the watcher knows about the plugins that run at the start.
pub(crate) struct Start {
    pub(crate) manifests: Vec<crate::plugin::Manifest>,
    pub(crate) graph: crate::plugin::Resolved,
    pub(crate) providers: BTreeMap<PluginId, crate::plugin::host::start::Provider>,
    pub(crate) natives: std::collections::BTreeSet<PluginId>,
}

pub(crate) fn live_of(
    settings: &PluginSettings,
    pipeline: &PipelineSettings<'_>,
    packages: &[crate::plugin::host::discover::Package],
    start: Start,
) -> crate::plugin::host::reload::Live {
    let hashes = packages
        .iter()
        .flat_map(|p| {
            let h = crate::model::hash_bytes(&p.bytes);
            p.manifests.iter().map(move |m| (m.id.clone(), h))
        })
        .collect();
    crate::plugin::host::reload::Live {
        settings: settings.clone(),
        manifests: start.manifests,
        files: packages
            .iter()
            .map(|p| (p.file.clone(), p.clone()))
            .collect(),
        config_text: pipeline
            .config_path
            .as_deref()
            .and_then(|p| std::fs::read_to_string(p).ok()),
        natives: start.natives,
        hashes,
        graph: start.graph,
        providers: start.providers,
        registry_data: pipeline.registry_data.clone(),
    }
}
