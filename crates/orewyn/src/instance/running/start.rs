//! Pieces of the start of an instance.

use std::net::SocketAddr;
use std::time::Duration;

use crate::config::Config;
use crate::net::{ConnectionConfig, Listener};
use anyhow::Context as _;

/// Binds the listener of the game and says where it listens.
pub(super) async fn bind_game(config: &Config) -> anyhow::Result<(Listener, SocketAddr)> {
    let limits = crate::instance::settings::limits(config);
    let listener = Listener::bind(config.bind, limits, ConnectionConfig::default())
        .await
        .with_context(|| format!("binding {}", config.bind))?;
    let addr = listener.local_addr()?;
    Ok((listener, addr))
}

/// The longest that the config lets one plugin call take.
pub(super) fn longest_call(config: &Config) -> Duration {
    // ponytail: a plugin that a reload adds after a start with no `raise-limits` keeps the
    // shorter wait, so a slow status answer of it gets the defaults. Make the wait follow the
    // live plugins if one needs it.
    let hard = config.plugin_limits.hard_deadline;
    if config.plugins.raised.is_empty() {
        hard
    } else {
        hard.max(Duration::from_millis(crate::plugin::MAX_HARD_DEADLINE_MS))
    }
}

/// A random version 4 UUID for the instance's session ID.
pub(super) fn random_uuid() -> anyhow::Result<uuid::Uuid> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("no randomness: {e}"))?;
    Ok(uuid::Builder::from_random_bytes(bytes).into_uuid())
}
