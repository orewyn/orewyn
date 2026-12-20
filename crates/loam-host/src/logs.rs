//! Plugin log lines in the instance log, each with its plugin ID.

/// Writes a line. Level: 0 trace, 1 debug, 2 info, 3 warn, 4 error.
pub fn line(plugin: &str, level: u8, message: &str) {
    match level {
        0 => tracing::trace!(plugin, "{message}"),
        1 => tracing::debug!(plugin, "{message}"),
        2 => tracing::info!(plugin, "{message}"),
        3 => tracing::warn!(plugin, "{message}"),
        _ => tracing::error!(plugin, "{message}"),
    }
}
