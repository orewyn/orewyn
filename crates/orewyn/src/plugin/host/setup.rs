//! Pieces of the start that `prepare` puts together: the plan, the engine,
//! the kernel config and what the reload watcher knows.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::config::{PluginLimits, PluginSettings};
use crate::kernel::{KernelConfig, Worlds};
use crate::model::WorldSet;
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
    world_set: &WorldSet,
    limits: PluginLimits,
    pipeline: &PipelineSettings<'_>,
    tx: crate::kernel::reload::ReloadSender,
    initial: crate::plugin::host::reload::watch::Fingerprint,
) -> crate::plugin::host::reload::Context {
    crate::plugin::host::reload::Context {
        engine: Arc::clone(engine),
        registry: Arc::clone(registry),
        worlds,
        world_set: world_set.clone(),
        limits,
        max_rounds: pipeline.regions.max_call_rounds,
        services: Arc::clone(&pipeline.services),
        settings: pipeline.reload,
        config_path: pipeline.config_path.clone(),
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
    limits: PluginLimits,
    world_set: &WorldSet,
    graph: &crate::plugin::Resolved,
    placements: &BTreeMap<PluginId, crate::plugin::host::placement::Placement>,
    spares: usize,
) -> Result<Arc<HostEngine>, BootError> {
    let world_scoped = placements
        .values()
        .filter(|p| p.scope == crate::plugin::Scope::World)
        .count();
    let world_copies = (world_set.max * world_scoped).min(limits.max_copies as usize);
    let others = graph.enabled.len().saturating_sub(world_scoped) + world_copies + spares;
    let copies = others + crate::plugin::host::jobs::THREADS;
    HostEngine::new(copies, &settings.cache_dir)
        .map(Arc::new)
        .map_err(|e| BootError::Engine(format!("{e:#}")))
}

pub(crate) fn kernel_config(
    toggles: &BTreeMap<String, bool>,
    limits: PluginLimits,
    pipeline: &PipelineSettings<'_>,
    tick: std::time::Duration,
) -> KernelConfig {
    KernelConfig {
        // The plan has parsed the keys already, so this cannot fail.
        parts: crate::plugin::Parts::of(toggles).unwrap_or_default(),
        tick,
        status_batch: 256,
        traps_before_disable: limits.traps_before_disable,
        max_copies: limits.max_copies as usize,
        merge_buffer: pipeline.regions.merge_buffer_sections,
        split_delay: pipeline.regions.split_delay_ticks,
        simulation_distance: pipeline.regions.simulation_distance_chunks,
        random_tick_speed: pipeline.regions.random_tick_speed,
        workers: pipeline.regions.workers as usize,
        generation_threads: pipeline.regions.generation_threads as usize,
        max_call_rounds: pipeline.regions.max_call_rounds,
        reload_budget: Some(pipeline.reload.budget),
        save_interval: pipeline.reload.save_interval_ticks,
    }
}

/// What the watcher knows about the plugins that run at the start.
pub(crate) struct Start {
    pub(crate) manifests: Vec<crate::plugin::Manifest>,
    pub(crate) graph: crate::plugin::Resolved,
    pub(crate) placements: BTreeMap<PluginId, crate::plugin::host::placement::Placement>,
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
        placements: start.placements,
        providers: start.providers,
    }
}
