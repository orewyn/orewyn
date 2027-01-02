//! Loading the plugins and building the kernel parts, for a running host and for a headless one.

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
use crate::plugin::host::native::NativePlugin;
use crate::plugin::host::plan::initial_off;
use crate::plugin::host::setup::{
    Start, checked_plan, kernel_config, live_of, make_engine, reload_context,
};
use crate::plugin::host::status;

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
    natives: Vec<Box<dyn NativePlugin>>,
    events: EdgeEvents,
    tick: std::time::Duration,
    pipeline: &PipelineSettings<'_>,
) -> Result<(KernelParts, Prepared), BootError> {
    // Before any file is read: a change after this is a change to reload.
    let initial = watch::fingerprint(pipeline.config_path.as_deref(), &settings.dir);
    let packages = discover(&settings.dir)?;
    let (manifests, origins, native_map) = collect(&packages, natives)?;
    crate::plugin::host::collect::warn_removed_keys(&manifests);
    let mut off = initial_off(&manifests, settings)?;
    let refused = pipeline.registry_data.refused.iter();
    off.extend(refused.map(|(id, r)| (id.clone(), r.why.clone())));
    let graph = checked_plan(&manifests, &off, settings, pipeline)?;
    let spares = spares::room(&manifests, &graph.enabled, &pipeline.regions);
    let engine = make_engine(settings, &graph, spares, events.clock())?;
    let natives_ids = native_ids(&origins);
    let handles = SharedHandles::new();
    let worlds = Arc::new(worlds_for(&handles, world_set, &limits, pipeline));
    crate::plugin::host::preload::load_data(&manifests, &graph.enabled, &worlds, pipeline);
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
            raised: &settings.raised,
            worlds: Arc::clone(&worlds),
            state_max: pipeline.reload.state_max_bytes,
            threads: settings.threads,
        },
        &engine,
        limits,
        &registry,
    );
    let report = status::at_start(pipeline, &manifests, &graph, settings, &loaded);
    let generators = pipeline.generators.iter().map(|g| g.plugin());
    crate::plugin::host::required::check(&manifests, generators, &graph, &loaded.failed)?;
    let (graph_copy, providers) = (graph.clone(), loaded.providers);
    let worlds_ctx = Arc::clone(&worlds);
    let parts = KernelParts {
        world_set: world_set.clone(),
        events,
        commands: pipeline.commands.clone(),
        slots: loaded.slots,
        worlds,
        chunk_worlds: BTreeMap::new(),
        templates: TemplateWorlds::default(),
        graph,
        registry: Arc::clone(&registry),
        handles,
        players: pipeline.players.clone(),
        config: kernel_config(settings, limits, pipeline, tick),
        events_settings: kernel_settings(settings, pipeline.events)?,
        recording: None,
        reload: Some(rx),
    };
    let reload = reload_context(
        &engine, &registry, worlds_ctx, limits, pipeline, tx, initial,
    );
    let live = live_of(
        settings,
        pipeline,
        &packages,
        Start {
            manifests,
            graph: graph_copy,
            providers,
            natives: natives_ids,
        },
    );
    Ok((
        parts,
        Prepared {
            registry,
            report,
            engine,
            packages: digests(&packages, folder_digests),
            reload: Some((reload, live)),
        },
    ))
}

/// Gives the kernel the folder of each plugin that runs, and gives the
/// digests of their files.
fn load_folders(
    settings: &PluginSettings,
    manifests: &[Arc<crate::plugin::Manifest>],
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
        .map(|p| (p.file.clone(), p.hash))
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
            entities: limits.entities as usize,
        },
    );
    worlds.set_dialogs(crate::kernel::DialogIds {
        packs: pipeline.services.data_packs.packs(),
        registry: Arc::clone(&pipeline.commands.dialogs),
        tags: pipeline.commands.dialog_tags.clone(),
    });
    if let Some(loot) = &pipeline.loot {
        worlds.set_loot_book(Arc::clone(loot));
    }
    if let Some(advancements) = &pipeline.players.advancements {
        let book: Arc<dyn crate::model::Advancements> = Arc::clone(advancements);
        worlds.set_advancement_book(book);
    }
    if let Some(ids) = &pipeline.players.statistic_keys {
        worlds.set_statistic_ids(Arc::clone(ids));
    }
    if let Some(facts) = &pipeline.facts {
        worlds.set_facts(Arc::clone(facts));
    }
    worlds
}
