//! Plugin log lines in the instance log, each with its plugin ID.

use std::fmt::Display;

/// The target of a plugin's own lines, by which `log-level` of its table finds
/// them.
pub(crate) const TARGET: &str = "orewyn::plugin";

/// Writes a line. Level: 0 trace, 1 debug, 2 info, 3 warn, 4 error.
pub fn line(plugin: impl Display, level: u8, message: &str) {
    match level {
        0 => tracing::trace!(target: TARGET, { plugin.id = %plugin }, "{message}"),
        1 => tracing::debug!(target: TARGET, { plugin.id = %plugin }, "{message}"),
        2 => tracing::info!(target: TARGET, { plugin.id = %plugin }, "{message}"),
        3 => tracing::warn!(target: TARGET, { plugin.id = %plugin }, "{message}"),
        _ => tracing::error!(target: TARGET, { plugin.id = %plugin }, "{message}"),
    }
}
