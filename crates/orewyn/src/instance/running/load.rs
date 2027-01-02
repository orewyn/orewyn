//! Reading the data of the instance and starting the kernel with its plugins.
//! It reads files and compiles plugins, so it does not hold up the runtime.

use crate::clock::Clock;
use crate::instance::prepared::path_data;
use crate::plugin::logs;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use orewyn_datapack::{Content, Packs};
use tokio::runtime::{Handle, RuntimeFlavor};

use crate::config::Config;
use crate::instance::cluster::{Outbox, PlayerHolds};
use crate::instance::tagged::Tagged;
use crate::instance::world_providers::{self, WorldProviders};
use crate::instance::{
    advancements, backup, commands, facts, hardcore, pack_reload, player_store, replay, settings,
    vanilla,
};
use crate::kernel::CommandEnv;
use crate::kernel::replay::RecordingRequest;
use crate::model::access::Access;
use crate::model::{EdgeEvents, EdgeLink, RegistrySync};
use crate::plugin::PluginId;
use crate::plugin::host::{
    ClusterCalls, Declared, Host, NativePlugin, PipelineSettings, RegistryData,
};
use orewyn_shared::world::BiomeRegistry;

/// What the start was asked for.
pub(super) struct Start<'a> {
    pub(super) config: &'a Config,
    pub(super) natives: Vec<Box<dyn NativePlugin>>,
    pub(super) recording: Option<RecordingRequest>,
    pub(super) providers: &'a WorldProviders,
    pub(super) access: Arc<Access>,
    /// Where the cluster calls of the plugins go.
    pub(super) calls: ClusterCalls,
    /// Where the players of a cluster are kept.
    pub(super) outbox: Option<Outbox>,
    /// Where the chat lines for the other game instances go.
    pub(super) chat: Option<tokio::sync::mpsc::Sender<crate::model::ClusterSaid>>,
    pub(super) clock: Arc<dyn Clock>,
}

/// The running kernel, and what the listener needs of what was loaded.
pub(super) struct Loaded {
    pub(super) host: Host,
    pub(super) worlds: crate::model::WorldSet,
    pub(super) blocks: Arc<orewyn_shared::world::BlockRegistry>,
    pub(super) spawns: crate::model::Spawns,
    pub(super) tags: crate::model::LiveTags,
    pub(super) registries: RegistrySync,
    pub(super) players: Option<PlayerHolds>,
}

/// Runs `work`, which blocks, so that the other tasks of a runtime with
/// several threads go on: the management protocol answers during a start.
pub(crate) fn off_the_runtime<T>(work: impl FnOnce() -> T) -> T {
    if Handle::current().runtime_flavor() == RuntimeFlavor::MultiThread {
        tokio::task::block_in_place(work)
    } else {
        work()
    }
}

/// Reads the data and starts the kernel, which takes its events from `events`.
pub(super) fn load(
    start: Start<'_>,
    link: &EdgeLink,
    events: EdgeEvents,
) -> anyhow::Result<Loaded> {
    let (config, clock) = (start.config, start.clock);
    let (read, registry_data) = vanilla::read(config, &start.natives)?;
    let items = Arc::new(vanilla::items(&config.data_dir)?);
    let chunked = world_providers::chunked(config, &read, start.providers, None, &*clock)?;
    let (registries, packs, content) = (read.registries, read.packs, read.content);
    let mut worlds = settings::with_spawns(settings::world_set(config), &chunked);
    hardcore::mark(config, &mut worlds, hardcore::Save::Write)?;
    let mut commands = commands::env(config, start.access, &packs, &content.tags);
    let game_mode = commands::restore_default_game_mode(&commands, &worlds.default)?;
    let recording = start
        .recording
        .map(|r| replay::record::with_saved(r, &chunked.seeds, game_mode));
    let names = crate::instance::directory::of(config, Arc::clone(&clock))?;
    commands.directory = names.for_commands();
    commands.seeds = chunked.seeds;
    let biomes = of_registries(&mut commands, &registries);
    commands.cluster = start.chat;
    let (spawns, tags) = (commands.spawns.clone(), commands.tags.clone());
    let holds = PlayerHolds::of(start.outbox, &clock);
    let shared = holds.as_ref();
    let mut players =
        player_store::settings(config, chunked.physics, &items, shared, &packs, &content)?;
    players.hardcore.clone_from(&worlds.hardcore);
    let (book, reload) = advancements::of(config, &players.items, biomes, shared, &content, clock);
    players.advancements = book;
    let services = settings::services(
        config,
        link,
        names,
        start.calls,
        Arc::clone(&packs),
        players.tests.clone(),
    )?;
    commands.backups = Some(backup::store(config, services.database.database()));
    let facts = facts::facts(&config.data_dir, &players.items, &registries, &content);
    let providers = Providers {
        blocks: Arc::clone(&chunked.blocks),
        biomes: chunked.biomes,
        tagged: Arc::new(Mutex::new(chunked.tagged)),
        plugins: declared(&registry_data),
    };
    let loot = reloadable(
        config, &packs, &players, &services, providers, &content, reload,
    );
    let host = Host::start(
        &config.plugins,
        config.plugin_limits,
        &worlds,
        start.natives,
        events,
        config.tick_length,
        PipelineSettings {
            events: &config.events,
            regions: config.regions,
            reload: config.reload,
            config_path: config.source.clone(),
            server_properties: config.server_properties.clone(),
            recording,
            chunk_worlds: chunked.worlds,
            templates: chunked.templates,
            generators: chunked.generators.into_values().collect(),
            mobs: chunked.mobs,
            commands,
            players,
            loot: Some(loot),
            paths: Some(path_data(&config.data_dir, &chunked.blocks, &content)),
            facts: Some(facts),
            services,
            registry_data,
        },
    )?;
    Ok(Loaded {
        host,
        worlds,
        blocks: chunked.blocks,
        spawns,
        tags,
        registries,
        players: holds,
    })
}

/// What a reload reads the providers of the worlds again with.
struct Providers {
    blocks: Arc<orewyn_shared::world::BlockRegistry>,
    biomes: BiomeRegistry,
    tagged: Arc<Mutex<Tagged>>,
    /// The registry files of the plugins.
    plugins: BTreeMap<PluginId, Declared>,
}

/// The loot tables, and with them what a plugin's reload of the data packs runs.
fn reloadable(
    config: &Config,
    packs: &Arc<Packs>,
    players: &crate::kernel::PlayerSettings,
    services: &crate::plugin::host::HostServices,
    providers: Providers,
    content: &Arc<Content>,
    advancements: Option<advancements::Reload>,
) -> Arc<crate::vanilla::loot::Book> {
    let loot = vanilla::loot(&config.data_dir, content);
    services.pack_reload(pack_reload::Reload::new(pack_reload::Parts {
        config: config.clone(),
        packs: Arc::clone(packs),
        items: Arc::clone(&players.items),
        loot: Arc::clone(&loot),
        advancements,
        files: Arc::clone(&services.data_packs),
        blocks: providers.blocks,
        biomes: providers.biomes,
        tagged: providers.tagged,
        plugins: providers.plugins,
    }));
    loot
}

/// The files that hold, as a reload of the data packs reads them again.
fn declared(data: &RegistryData) -> BTreeMap<PluginId, Declared> {
    let held = data.held.iter();
    held.map(|(id, files)| {
        let files = files.clone();
        let may_add = true;
        (id.clone(), Declared { files, may_add })
    })
    .collect()
}

/// Gives `commands` what the registries name, and returns the biomes among them.
fn of_registries(commands: &mut CommandEnv, registries: &RegistrySync) -> BiomeRegistry {
    commands.dialogs = commands::dialogs(registries);
    #[cfg(feature = "java")]
    {
        let codec = crate::edge::ComponentCodec::new(registries);
        commands.components = Some(Arc::new(codec));
    }
    let biomes = world_providers::biome_registry(registries);
    commands.biomes = (0..u32::try_from(biomes.len()).unwrap_or(0))
        .filter_map(|id| biomes.name(id).map(str::to_owned))
        .collect();
    biomes
}

/// Says why each plugin that is off is off.
pub(crate) fn log_disabled(host: &Host) {
    for (plugin, why) in &host.report().disabled {
        tracing::info!(plugin.id = %plugin, exception.message = %logs::cut(why), "plugin is off");
    }
}
