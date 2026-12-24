//! The config as the edge and the kernel read it.

use orewyn_host::db::{Database, Limits as DatabaseLimits, PluginDb};
use orewyn_host::{HostServices, Locator, Renderer};
use orewyn_model::EdgeLink;
use std::sync::Arc;

use orewyn_config::{Compression, Config, Forwarding, Mode};
use orewyn_edge::{Auth, EdgeSettings};
use orewyn_net::Limits;
use orewyn_net::auth::session::SessionService;

/// The persistent worlds of the config, as the kernel and the edge read them.
pub(crate) fn world_set(config: &Config) -> orewyn_model::WorldSet {
    orewyn_model::WorldSet {
        default: config.worlds.default.clone(),
        max: config.worlds.max,
        worlds: config
            .worlds
            .worlds
            .iter()
            .map(|w| orewyn_model::WorldInfo {
                id: w.id.clone(),
                spawn: w.spawn,
            })
            .collect(),
    }
}

/// The rules of players that the config sets.
pub(crate) fn player_settings(config: &Config) -> orewyn_kernel::PlayerSettings {
    orewyn_kernel::PlayerSettings {
        game_modes: config
            .worlds
            .worlds
            .iter()
            .filter_map(|w| {
                let mode = orewyn_model::GameMode::parse(w.game_mode.as_deref()?)?;
                Some((w.id.clone(), mode))
            })
            .collect(),
        view_distance: config.worlds.view_distance,
        ..orewyn_kernel::PlayerSettings::default()
    }
}

/// The settings of the edge, mapped from the config.
pub(crate) fn edge_settings(
    config: &Config,
    greeting: crate::greeting::Greeting,
    worlds: orewyn_model::WorldSet,
    blocks: Option<Arc<orewyn_world::BlockRegistry>>,
    access: Arc<orewyn_model::access::Access>,
    spawns: orewyn_model::Spawns,
    player_type: i32,
) -> EdgeSettings {
    EdgeSettings {
        motd: config.motd.clone(),
        favicon: greeting.favicon,
        server_links: config.join.links.clone(),
        code_of_conduct: greeting.code_of_conduct,
        max_players: config.max_players,
        handshake_timeout: config.login_timeout,
        pre_play_timeout: config.pre_play_timeout,
        max_packets_per_second: config.max_packets_per_second,
        max_logins_per_address_per_minute: config.max_logins_per_address_per_minute,
        compression: match config.compression {
            Compression::Off => None,
            Compression::Threshold(t) => Some(t),
        },
        allow_transfers: config.allow_transfers,
        keep_alive_interval: config.keep_alive_interval,
        keep_alive_timeout: config.keep_alive_timeout,
        worlds,
        dimension_types: config
            .worlds
            .worlds
            .iter()
            .map(|w| (w.id.clone(), w.dimension.clone()))
            .collect(),
        view_distance: config.worlds.view_distance,
        simulation_distance: config.regions.simulation_distance_chunks,
        blocks,
        access,
        spawns,
        player_type,
    }
}

/// The world set, with the spawn points that storage or a generator found.
pub(crate) fn with_spawns(
    mut set: orewyn_model::WorldSet,
    found: &crate::world_providers::Chunked,
) -> orewyn_model::WorldSet {
    for w in &mut set.worlds {
        if let Some(spawn) = found.spawns.get(&w.id) {
            w.spawn = *spawn;
        }
    }
    set
}

/// How players are checked: by a proxy, by Mojang or not at all.
pub(crate) fn auth(config: &Config) -> anyhow::Result<Auth> {
    if let Forwarding::Velocity { secret_file } = &config.forwarding {
        let variable = std::env::var_os(crate::forwarding::SECRET_VARIABLE);
        let secret = crate::forwarding::secret(variable, secret_file)?;
        tracing::info!(
            "Velocity forwarding is on: only players from the proxy can join, and \
             online-mode has no effect; let only the proxy reach this port"
        );
        return Ok(Auth::Forwarded(secret));
    }
    Ok(match config.mode {
        Mode::Online => Auth::Online(Arc::new(SessionService::new(
            &config.services_discovery_url,
            config.session_timeout,
        )?)),
        Mode::Offline => {
            tracing::warn!("offline mode: players are not checked; use it only for development");
            Auth::Offline
        }
    })
}

/// The connection limits. Behind a proxy every player has the proxy's address,
/// so the limit per address would be a second, smaller player limit.
pub(crate) fn limits(config: &Config) -> Limits {
    Limits {
        max_connections: config.max_connections,
        max_per_address: match config.forwarding {
            Forwarding::None => config.max_connections_per_address,
            Forwarding::Velocity { .. } => config.max_connections,
        },
    }
}

/// The host services that answer in a later tick, through `link`.
pub(crate) fn services(config: &Config, link: &EdgeLink) -> anyhow::Result<Arc<HostServices>> {
    Ok(Arc::new(HostServices {
        offline_mode: config.offline_mode(),
        setting_read: Some(crate::redact::protect_setting),
        database: database(config, link.clone())?,
        structures: Locator::new(link.clone())?,
        images: Renderer::new(link.clone())?,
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
    let database = Database::new(config.database.url.clone(), limits, runtime.clone())?;
    let configured = config.plugins.namespaces.clone();
    Ok(PluginDb::new(database, link, runtime, configured))
}
