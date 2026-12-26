//! Plugin log lines in the instance log, each with its plugin ID.
//!
//! A line has a size limit, and each plugin a number of lines of each level in a window of
//! 10 seconds, so that a plugin cannot fill the log
//! ([ADR-0306](../../../../docs/adr/ADR-0306-limits-the-review-left-open.md)).

use std::collections::BTreeMap;
use std::fmt::{self, Display};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use orewyn_shared::world::telemetry::Value;

use crate::model::window::{Pass, Window};

/// The target of a plugin's own lines, by which `log-level` of its table finds
/// them.
pub(crate) const TARGET: &str = "orewyn::plugin";

/// The most bytes of one message; the rest is cut off.
const MESSAGE_BYTES: usize = 4096;

/// The lines of one level that one plugin writes in a window. Each level has its own, so a
/// flood of debug lines takes no warning with it.
const LINES: u32 = 1000;

/// The window of each plugin and level. The log is one for the process, and so are these.
static WINDOWS: Mutex<BTreeMap<(String, u8), Window>> = Mutex::new(BTreeMap::new());

fn admit(plugin: &str, level: u8) -> Pass {
    // The counts stay usable after a panic elsewhere.
    let mut windows = WINDOWS.lock().unwrap_or_else(PoisonError::into_inner);
    let window = windows
        .entry((plugin.to_owned(), level.min(4)))
        .or_default();
    window.pass(Instant::now(), LINES)
}

/// `message`, cut at a character so that it has at most [`MESSAGE_BYTES`], and the mark
/// that says so.
fn bounded(message: &str) -> (&str, &'static str) {
    if message.len() <= MESSAGE_BYTES {
        return (message, "");
    }
    let end = message.floor_char_boundary(MESSAGE_BYTES);
    (message.get(..end).unwrap_or_default(), " [cut]")
}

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
    let plugin = plugin.to_string();
    match admit(&plugin, level) {
        Pass::Yes => {}
        Pass::FirstRefusal => {
            tracing::warn!(
                plugin.id = %plugin,
                "the plugin writes too many log lines; some are left out"
            );
            return;
        }
        Pass::No => return,
    }
    let (message, cut) = bounded(message);
    let own: Option<&(dyn std::error::Error + 'static)> =
        if own.0.is_empty() { None } else { Some(own) };
    macro_rules! write_at {
        ($level:ident) => {
            tracing::$level!(
                target: TARGET,
                { plugin.id = %plugin, plugin.attributes = own },
                "{message}{cut}"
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

#[cfg(test)]
mod tests;
