//! The config as the edge and the kernel read it.

use std::sync::Arc;

use loam_config::{Compression, Config};
use loam_edge::EdgeSettings;

/// The persistent worlds of the config, as the kernel and the edge read them.
pub(crate) fn world_set(config: &Config) -> loam_model::WorldSet {
    loam_model::WorldSet {
        default: config.worlds.default.clone(),
        max: config.worlds.max,
        worlds: config
            .worlds
            .worlds
            .iter()
            .map(|w| loam_model::WorldInfo {
                id: w.id.clone(),
                spawn: w.spawn,
            })
            .collect(),
    }
}

/// The rules of players that the config sets.
pub(crate) fn player_settings(config: &Config) -> loam_kernel::PlayerSettings {
    loam_kernel::PlayerSettings {
        game_modes: config
            .worlds
            .worlds
            .iter()
            .filter_map(|w| {
                let mode = loam_model::GameMode::parse(w.game_mode.as_deref()?)?;
                Some((w.id.clone(), mode))
            })
            .collect(),
        view_distance: config.worlds.view_distance,
        ..loam_kernel::PlayerSettings::default()
    }
}

/// The settings of the edge, mapped from the config.
pub(crate) fn edge_settings(
    config: &Config,
    favicon: Option<Vec<u8>>,
    worlds: loam_model::WorldSet,
    blocks: Option<Arc<loam_world::BlockRegistry>>,
    access: Arc<loam_model::access::Access>,
    spawns: loam_model::Spawns,
    player_type: i32,
) -> EdgeSettings {
    EdgeSettings {
        motd: config.motd.clone(),
        favicon,
        max_players: config.max_players,
        handshake_timeout: config.login_timeout,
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
    mut set: loam_model::WorldSet,
    found: &crate::world_providers::Chunked,
) -> loam_model::WorldSet {
    for w in &mut set.worlds {
        if let Some(spawn) = found.spawns.get(&w.id) {
            w.spawn = *spawn;
        }
    }
    set
}
