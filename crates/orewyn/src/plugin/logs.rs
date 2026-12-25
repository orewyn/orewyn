//! Plugin log lines in the instance log, each with its plugin ID.

use std::fmt::{self, Display};

use orewyn_shared::world::telemetry::Value;

/// The target of a plugin's own lines, by which `log-level` of its table finds
/// them.
pub(crate) const TARGET: &str = "orewyn::plugin";

/// The attributes that a plugin gave its line, by their full names.
///
/// The fields of `tracing` have names that are known when the instance is built, and these are
/// not. An error is the one value that a visitor can turn back into its type, so they travel as
/// one, and the log formats write each as an attribute.
#[derive(Debug)]
pub(crate) struct OwnAttributes(pub(crate) Vec<(String, Value)>);

impl Display for OwnAttributes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, (name, value)) in self.0.iter().enumerate() {
            let space = if i == 0 { "" } else { " " };
            write!(f, "{space}{name}={value}")?;
        }
        Ok(())
    }
}

impl std::error::Error for OwnAttributes {}

/// Writes a line. Level: 0 trace, 1 debug, 2 info, 3 warn, 4 error.
pub fn line(plugin: impl Display, level: u8, message: &str) {
    with(plugin, level, message, &OwnAttributes(Vec::new()));
}

/// Writes a line with attributes.
pub(crate) fn with(plugin: impl Display, level: u8, message: &str, own: &OwnAttributes) {
    let own: Option<&(dyn std::error::Error + 'static)> =
        if own.0.is_empty() { None } else { Some(own) };
    macro_rules! write_at {
        ($level:ident) => {
            tracing::$level!(
                target: TARGET,
                { plugin.id = %plugin, plugin.attributes = own },
                "{message}"
            )
        };
    }
    match level {
        0 => write_at!(trace),
        1 => write_at!(debug),
        2 => write_at!(info),
        3 => write_at!(warn),
        _ => write_at!(error),
    }
}
