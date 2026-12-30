//! The settings of the edge and of its listener, mapped from the config.

use crate::clock::Clock;
use std::sync::Arc;

use crate::config::{Compression, Config, Forwarding, Mode, ProxyConnections};
use crate::edge::{Auth, ChatSigning, EdgeSettings};
use crate::net::Limits;
use crate::net::auth::session::{ServiceKeys, SessionService};
use crate::telemetry::Instruments;

/// The settings of the edge, mapped from the config.
pub(super) fn edge_settings(
    config: &Config,
    greeting: crate::instance::java::greeting::Greeting,
    worlds: crate::model::WorldSet,
    blocks: Option<Arc<orewyn_shared::world::BlockRegistry>>,
    access: Arc<crate::model::access::Access>,
    (spawns, tags): (crate::model::Spawns, crate::model::LiveTags),
    ids: crate::instance::vanilla::EdgeIds,
) -> EdgeSettings {
    EdgeSettings {
        favicon: greeting.favicon,
        server_links: config.join.links.clone(),
        code_of_conduct: greeting.code_of_conduct,
        resource_pack: greeting.resource_pack,
        handshake_timeout: config.login_timeout,
        pre_play_timeout: config.pre_play_timeout,
        max_packets_per_second: config.max_packets_per_second,
        chat_spam_threshold_seconds: config.chat_spam_threshold_seconds,
        command_spam_threshold_seconds: config.command_spam_threshold_seconds,
        max_logins_per_address_per_minute: config.max_logins_per_address_per_minute,
        compression: match config.compression {
            Compression::Off => None,
            Compression::Threshold(t) => Some(t),
        },
        keep_alive_interval: config.keep_alive_interval,
        keep_alive_timeout: config.keep_alive_timeout,
        worlds,
        dimension_types: crate::instance::settings::dimension_types(config),
        view_distance: None,
        simulation_distance: None,
        blocks,
        access,
        spawns,
        tags,
        player_type: ids.player_type,
        statistics: Arc::new(ids.statistics),
        chat: None,
    }
}

/// How chat signatures are checked. Mojang's keys are read in the background
/// from the start, so a game instance that takes no players reads none.
pub(super) fn chat_signing(
    config: &Config,
    instruments: Instruments,
    clock: Arc<dyn Clock>,
) -> anyhow::Result<Option<ChatSigning>> {
    let require = match config.chat_signing {
        crate::config::ChatSigning::Require => true,
        crate::config::ChatSigning::Relay => false,
        crate::config::ChatSigning::Off => return Ok(None),
    };
    let keys = ServiceKeys::default();
    let checked =
        !matches!(config.mode, Mode::Offline) || !matches!(config.forwarding, Forwarding::None);
    if checked {
        let url = &config.services_discovery_url;
        let service =
            SessionService::new(url, config.session_timeout, clock)?.measured(instruments);
        let refreshed = keys.clone();
        tokio::spawn(async move { refreshed.refresh(&service).await });
    }
    Ok(Some(ChatSigning { require, keys }))
}

/// How players are checked: by a proxy, by Mojang or not at all.
pub(super) fn auth(
    config: &Config,
    instruments: Instruments,
    clock: Arc<dyn Clock>,
) -> anyhow::Result<Auth> {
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
        Mode::Online => {
            let url = &config.services_discovery_url;
            let service = SessionService::new(url, config.session_timeout, clock)?;
            let service = service
                .checking_addresses(config.proxy_connections == ProxyConnections::Prevented)
                .measured(instruments);
            Auth::Online(Arc::new(service))
        }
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
