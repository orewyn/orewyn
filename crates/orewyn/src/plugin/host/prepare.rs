//! Loading the plugins and building the kernel parts, for a running host and for a headless one.

use crate::kernel::path::PathStates;
use crate::kernel::{Registry, TemplateWorlds};
use crate::plugin::host::events::kernel_settings;
use crate::plugin::host::reload::watch;
use crate::plugin::host::spares;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::config::{PluginLimits, PluginSettings};
use crate::kernel::replay::Stepper;
use crate::kernel::{KernelParts, SharedHandles, WorldLimits, Worlds};
use crate::model::{EdgeEvents, WorldSet};
use crate::plugin::PluginId;

use crate::plugin::host::boot::LoadReport;
use crate::plugin::host::collect::collect;
use crate::plugin::host::discover::discover;
use crate::plugin::host::engine::HostEngine;
use crate::plugin::host::error::BootError;
use crate::plugin::host::events::PipelineSettings;
use crate::plugin::host::load::{Origin, Sources, load};
use crate::plugin::host::native::NativeFoundation;
use crate::plugin::host::placement;
use crate::plugin::host::plan::initial_off;
use crate::plugin::host::setup::{
    Start, checked_plan, kernel_config, live_of, make_engine, reload_context,
};

/// What `start` and `headless` keep besides the kernel parts.
pub(crate) struct Prepared {
    pub(crate) registry: Arc<Registry>,
    pub(crate) report: LoadReport,
    pub(crate) engine: Arc<HostEngine>,
    pub(crate) packages: BTreeMap<String, u64>,
    /// What the watcher needs, and where it sends reload sets.
    pub(crate) reload: Option<(
        crate::plugin::host::reload::Context,
        crate::plugin::host::reload::Live,
    )>,
}

/// A kernel with no thread, for replays.
pub struct Headless {
    /// Runs one tick for each call.
    pub stepper: Stepper,
    /// Feeds recorded inputs to the stepper.
    pub link: crate::model::EdgeLink,
    /// The digest of each plugin package and each file of a plugin folder, by name.
    pub packages: BTreeMap<String, u64>,
    /// What loaded and what did not.
    pub report: LoadReport,
    pub(crate) _engine: Arc<HostEngine>,
    pub(crate) reload: Option<(
        crate::plugin::host::reload::Context,
        crate::plugin::host::reload::Live,
    )>,
}

impl Headless {
    /// Applies a recorded reload set at the start of the next step.
    ///
    /// # Errors
    ///
    /// A set that the checks refuse, or that cannot be built.
    pub fn reload(&mut self, record: &crate::kernel::replay::ReloadRecord) -> Result<(), String> {
        let Some((ctx, live)) = self.reload.as_mut() else {
            return Err("this replay has no plugins that can reload".into());
        };
        crate::plugin::host::reload::apply_record(ctx, live, record)
    }
}

fn native_ids(origins: &BTreeMap<PluginId, Origin>) -> std::collections::BTreeSet<PluginId> {
    origins
        .iter()
        .filter(|(_, o)| matches!(o, Origin::Native))
        .map(|(id, _)| id.clone())
        .collect()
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
    // Before any file is read: a change after this is a change to reload.
    let initial = watch::fingerprint(pipeline.config_path.as_deref(), &settings.dir);
    let packages = discover(&settings.dir)?;
    let (manifests, origins, native_map) = collect(&packages, natives)?;
    let off = initial_off(&manifests, settings)?;
    let graph = checked_plan(&manifests, &off, settings, pipeline)?;
    let placements = placement::decide(&manifests, &graph.enabled, settings, world_set)?;
    let spares = spares::room(&manifests, &graph.enabled, pipeline.regions.workers);
    let engine = make_engine(settings, limits, world_set, &graph, &placements, spares)?;
    let natives_ids = native_ids(&origins);
    let handles = SharedHandles::new();
    let worlds = Arc::new(worlds_for(&handles, world_set, &limits, pipeline));
    load_loot(&manifests, &graph.enabled, pipeline);
    load_paths(&manifests, &graph.enabled, &worlds, pipeline);
    let folder_digests = load_folders(settings, &manifests, &graph.enabled, &worlds, pipeline)?;
    let registry = Arc::new(Registry::new(Arc::new(handles.clone())));
    let (tx, rx) = std::sync::mpsc::channel();
    let loaded = load(
        &graph,
        Sources {
            services: Arc::clone(&pipeline.services),
            manifests: &manifests,
            origins: &origins,
            packages: &packages,
            natives: native_map,
            placements: &placements,
            raised: &settings.raised,
            worlds: Arc::clone(&worlds),
            max_rounds: pipeline.regions.max_call_rounds,
            state_max: pipeline.reload.state_max_bytes,
        },
        &engine,
        limits,
        &registry,
    );
    let report = crate::plugin::host::collect::report_of(&graph, &loaded);
    let (graph_copy, providers) = (graph.clone(), loaded.providers);
    let worlds_ctx = Arc::clone(&worlds);
    let parts = KernelParts {
        events,
        commands: pipeline.commands.clone(),
        slots: loaded.slots,
        world_plugins: loaded.world_plugins,
        worlds,
        world_set: world_set.clone(),
        chunk_worlds: BTreeMap::new(),
        templates: TemplateWorlds::default(),
        graph,
        registry: Arc::clone(&registry),
        handles,
        players: pipeline.players.clone(),
        config: kernel_config(limits, pipeline, tick),
        events_settings: kernel_settings(settings, pipeline.events)?,
        recording: None,
        reload: Some(rx),
    };
    let reload = reload_context(
        &engine, &registry, worlds_ctx, world_set, limits, pipeline, tx, initial,
    );
    let live = live_of(
        settings,
        pipeline,
        &packages,
        Start {
            manifests,
            graph: graph_copy,
            placements,
            providers,
            natives: natives_ids,
        },
    );
    let digests = digests(&packages, folder_digests);
    Ok((
        parts,
        Prepared {
            registry,
            report,
            engine,
            packages: digests,
            reload: Some((reload, live)),
        },
    ))
}

/// Reads the loot tables before the first tick when a plugin may use them.
fn load_loot(
    manifests: &[crate::plugin::Manifest],
    enabled: &[PluginId],
    pipeline: &PipelineSettings<'_>,
) {
    let wants = manifests
        .iter()
        .filter(|m| enabled.contains(&m.id))
        .any(|m| m.permissions.request.contains("host:loot/write"));
    if let Some(loot) = pipeline.loot.as_ref().filter(|_| wants)
        && let Err(why) = loot.load()
    {
        tracing::error!("the loot tables were not read: {why}");
    }
}

/// Reads the path data before the first tick when a plugin may ask for paths.
fn load_paths(
    manifests: &[crate::plugin::Manifest],
    enabled: &[PluginId],
    worlds: &Worlds,
    pipeline: &PipelineSettings<'_>,
) {
    let wants = manifests
        .iter()
        .filter(|m| enabled.contains(&m.id))
        .any(|m| m.permissions.request.contains("host:paths/find"));
    if !wants {
        return;
    }
    let file = &pipeline.path_report;
    let read = std::fs::read_to_string(file)
        .map_err(|e| e.to_string())
        .and_then(|text| PathStates::from_report(&text).map_err(|e| e.to_string()));
    match read {
        Ok(states) => worlds.set_path_states(Arc::new(states)),
        Err(why) => tracing::error!(
            "{}: {why}; plugins get no paths, run `cargo xtask extract-data`",
            file.display()
        ),
    }
}

/// Gives the kernel the folder of each plugin that runs, and gives the
/// digests of their files.
/// digests of their files.
fn load_folders(
    settings: &PluginSettings,
    manifests: &[crate::plugin::Manifest],
    enabled: &[PluginId],
    worlds: &Worlds,
    pipeline: &PipelineSettings<'_>,
) -> Result<BTreeMap<String, u64>, BootError> {
    let folders = crate::plugin::host::folders::load(&settings.dir, manifests, enabled)?;
    let digests = crate::plugin::host::folders::digests(&folders);
    pipeline.services.settings_read(folders.values());
    worlds.add_plugin_folders(folders);
    Ok(digests)
}

/// The digest of each package and of each file of a plugin folder, by name.
fn digests(
    packages: &[crate::plugin::host::discover::Package],
    folders: BTreeMap<String, u64>,
) -> BTreeMap<String, u64> {
    packages
        .iter()
        .map(|p| (p.file.clone(), crate::model::hash_bytes(&p.bytes)))
        .chain(folders)
        .collect()
}

fn worlds_for(
    handles: &SharedHandles,
    world_set: &WorldSet,
    limits: &PluginLimits,
    pipeline: &PipelineSettings<'_>,
) -> Worlds {
    let worlds = Worlds::new(
        handles.clone(),
        world_set.default.clone(),
        WorldLimits {
            max_worlds: world_set.max,
            bus_payload: limits.bus_payload_bytes as usize,
            bus_per_tick: limits.bus_messages_per_tick,
        },
    );
    if let Some(loot) = &pipeline.loot {
        worlds.set_loot_book(Arc::clone(loot));
    }
    worlds
}
