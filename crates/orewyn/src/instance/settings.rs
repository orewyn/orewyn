//! The config as the edge and the kernel read it.

use crate::model::EdgeLink;
use crate::plugin::host::db::{Database, Limits as DatabaseLimits, PluginDb};
use crate::plugin::host::{ClusterCalls, HostServices, JobPool, Locator, Renderer};
use crate::plugin::host::{PackFiles, PluginFetch, PluginProfiles, PluginTelemetry, VanillaFiles};
use std::sync::Arc;

use crate::config::Config;

/// The persistent worlds of the config, as the kernel and the edge read them.
pub(crate) fn world_set(config: &Config) -> crate::model::WorldSet {
    crate::model::WorldSet {
        default: config.worlds.default.clone(),
        max: config.worlds.max,
        worlds: config
            .worlds
            .worlds
            .iter()
            .map(|w| crate::model::WorldInfo {
                id: w.id.clone(),
                spawn: w.spawn,
                rotation: [0.0; 2],
            })
            .collect(),
        // Filled by `hardcore::mark`, which also reads the saves.
        hardcore: std::collections::BTreeSet::new(),
    }
}

/// The dimension type of each world of the config.
pub(crate) fn dimension_types(config: &Config) -> std::collections::BTreeMap<String, String> {
    let worlds = config.worlds.worlds.iter();
    worlds
        .map(|w| (w.id.clone(), w.dimension.clone()))
        .collect()
}

/// The settings that can change while the instance runs, as the config has them.
pub(crate) fn live(config: &Config) -> crate::model::LiveSettings {
    use crate::model::Setting;
    crate::model::LiveSettings::new([
        Setting::Motd(config.motd.clone()),
        Setting::MaxPlayers(config.max_players),
        Setting::UseAllowlist(config.white_list),
        Setting::AcceptTransfers(config.allow_transfers),
        Setting::ViewDistance(config.worlds.view_distance),
        Setting::EnforceAllowlist(config.sessions.enforce_whitelist),
        Setting::StatusReplies(config.sessions.enable_status),
        Setting::HideOnlinePlayers(config.sessions.hide_online_players),
        Setting::PlayerIdleTimeout(config.sessions.player_idle_timeout),
        Setting::OperatorUserPermissionLevel(config.sessions.op_permission_level.into()),
        Setting::PauseWhenEmptySeconds(config.play.pause_when_empty_seconds),
        Setting::SpawnProtectionRadius(config.play.spawn_protection),
        Setting::AllowFlight(config.play.allow_flight),
        Setting::GameMode(
            crate::model::GameMode::parse(&config.play.gamemode)
                .unwrap_or(crate::model::GameMode::Survival),
        ),
        Setting::ForceGameMode(config.play.force_gamemode),
        Setting::EntityBroadcastRange(config.play.entity_broadcast_range_percentage),
        Setting::SimulationDistance(config.regions.simulation_distance_chunks),
    ])
}

/// The rules of players that the config sets.
pub(crate) fn player_settings(config: &Config) -> crate::kernel::PlayerSettings {
    crate::kernel::PlayerSettings {
        difficulties: config
            .worlds
            .worlds
            .iter()
            .filter_map(|w| {
                let difficulty = crate::model::Difficulty::parse(w.difficulty.as_deref()?)?;
                Some((w.id.clone(), difficulty))
            })
            .collect(),
        game_modes: config
            .worlds
            .worlds
            .iter()
            .filter_map(|w| {
                let mode = crate::model::GameMode::parse(w.game_mode.as_deref()?)?;
                Some((w.id.clone(), mode))
            })
            .collect(),
        view_distance: config.worlds.view_distance,
        view_distance_limit: config.plugin_limits.view_distance,
        pinned_spawns: config
            .worlds
            .worlds
            .iter()
            .filter(|w| w.spawn_set)
            .map(|w| w.id.clone())
            .collect(),
        ..crate::kernel::PlayerSettings::default()
    }
}

/// The world set, with the spawn points that storage or a generator found.
pub(crate) fn with_spawns(
    mut set: crate::model::WorldSet,
    found: &crate::instance::world_providers::Chunked,
) -> crate::model::WorldSet {
    for w in &mut set.worlds {
        if let Some(&(spawn, rotation)) = found.spawns.get(&w.id) {
            w.spawn = spawn;
            w.rotation = rotation;
        }
    }
    set
}

/// The host services that answer in a later tick, through `link`.
pub(crate) fn services(
    config: &Config,
    link: &EdgeLink,
    names: Arc<crate::instance::directory::Names>,
    cluster: ClusterCalls,
    packs: Arc<orewyn_datapack::Packs>,
    saved_structures: Option<Arc<dyn crate::model::GameTests>>,
) -> anyhow::Result<Arc<HostServices>> {
    Ok(Arc::new(HostServices {
        commit: env!("OREWYN_COMMIT"),
        offline_mode: config.offline_mode(),
        instance_name: config.instance_name.clone(),
        game_instance: matches!(config.cluster, crate::config::Cluster::Game { .. }),
        setting_read: Some(crate::instance::redact::protect_setting),
        database: database(config, link.clone())?,
        structures: Locator::new(link.clone())?,
        vanilla: VanillaFiles::new(&config.data_dir),
        data_packs: PackFiles::new(packs),
        reload: Arc::default(),
        saved_structures,
        images: Renderer::new(link.clone())?,
        jobs: JobPool::new(link)?,
        cluster,
        profiles: PluginProfiles::new(names, link.clone()),
        fetch: PluginFetch::new(
            crate::instance::plugin_fetch::of(config.plugins.hosts.clone()),
            link.clone(),
        ),
        telemetry: Arc::new(PluginTelemetry::new(&link.instruments)),
    }))
}

/// The way of the plugins to the database, which connects when one of them
/// first asks for it. Replies come back through `link`.
fn database(config: &Config, link: EdgeLink) -> anyhow::Result<PluginDb> {
    let limits = DatabaseLimits {
        connections: config.database.max_connections,
        timeout: config.database.timeout,
        ..DatabaseLimits::default()
    };
    let runtime = tokio::runtime::Handle::current();
    let database = Database::measured(
        config.database.url.clone(),
        limits,
        runtime.clone(),
        link.instruments.clone(),
        Arc::new(crate::clock::SystemClock),
    )?;
    let configured = config.plugins.namespaces.clone();
    Ok(PluginDb::new(database, link, runtime, configured))
}
