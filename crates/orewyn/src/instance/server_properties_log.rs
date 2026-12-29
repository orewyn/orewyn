//! What a start says of the `server.properties` that it read: the names of the
//! properties, never a value ([ADR-2818](../../../../docs/adr/ADR-2818-the-config-wins-over-server-properties.md)).

use crate::config::Config;

/// Logs each property that is applied, that the config file hides, and that is
/// not applied, with why.
pub fn log_server_properties(config: &Config) {
    let Some(properties) = &config.server_properties else {
        return;
    };
    for name in &properties.applied {
        tracing::info!(
            minecraft.config.key = name,
            "applied a property of server.properties"
        );
    }
    for name in &properties.hidden {
        tracing::info!(
            minecraft.config.key = name,
            "the config file hides a property of server.properties"
        );
    }
    for (name, why) in &properties.notes {
        tracing::info!(
            minecraft.config.key = %name,
            minecraft.config.reason = %why,
            "a property of server.properties is not applied, or is applied with a change"
        );
    }
}
