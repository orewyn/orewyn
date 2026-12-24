//! The settings of the edge and of its listener, mapped from the config.

use std::sync::Arc;

use crate::config::{Compression, Config, Forwarding, Mode};
use crate::edge::{Auth, EdgeSettings};
use crate::net::Limits;
use crate::net::auth::session::SessionService;

/// The settings of the edge, mapped from the config.
pub(super) fn edge_settings(
    config: &Config,
    greeting: crate::instance::java::greeting::Greeting,
    worlds: crate::model::WorldSet,
    blocks: Option<Arc<orewyn_shared::world::BlockRegistry>>,
    access: Arc<crate::model::access::Access>,
    spawns: crate::model::Spawns,
    ids: crate::instance::vanilla::EdgeIds,
) -> EdgeSettings {
    EdgeSettings {
        motd: config.motd.clone(),
        favicon: greeting.favicon,
        server_links: config.join.links.clone(),
        code_of_conduct: greeting.code_of_conduct,
        resource_pack: greeting.resource_pack,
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
        player_type: ids.player_type,
        statistics: Arc::new(ids.statistics),
    }
}

/// How players are checked: by a proxy, by Mojang or not at all.
pub(super) fn auth(config: &Config) -> anyhow::Result<Auth> {
    if let Forwarding::Velocity { secret_file } = &config.forwarding {
        let variable = std::env::var_os(crate::instance::java::forwarding::SECRET_VARIABLE);
        let secret = crate::instance::java::forwarding::secret(variable, secret_file)?;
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
pub(super) fn limits(config: &Config) -> Limits {
    Limits {
        max_connections: config.max_connections,
        max_per_address: match config.forwarding {
            Forwarding::None => config.max_connections_per_address,
            Forwarding::Velocity { .. } => config.max_connections,
        },
    }
}
