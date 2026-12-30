//! Plugin log lines in the instance log, each with its plugin ID.
//!
//! A line has a size limit, and each plugin a number of lines of each level in a window of
//! 10 seconds, so that a plugin cannot fill the log
//! ([ADR-0306](../../../docs/adr/ADR-0306-limits-the-review-left-open.md)). Its text in a
//! line of the instance, such as its error, has the same limits
//! ([ADR-0636](../../../docs/adr/ADR-0636-limit-plugin-text-in-instance-lines.md)).

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::{self, Display};
use std::sync::{Mutex, PoisonError};

use orewyn_shared::world::telemetry::Value;

use crate::model::window::{Pass, Window};
use orewyn_model::clock::{Clock as _, SystemClock};

mod held;

pub use held::{Held, held, in_turn};

/// The target of a plugin's own lines, by which `log-level` of its table finds
/// them.
pub const TARGET: &str = "orewyn::plugin";

/// The most bytes of one message; the rest is cut off.
const MESSAGE_BYTES: usize = 4096;

/// The lines of one level that one plugin writes in a window. Each level has its own, so a
/// flood of debug lines takes no warning with it.
const LINES: u32 = 1000;

/// The lines with the error of one plugin that the instance writes in a window. One error is
/// enough to find a fault, and a plugin can fail in every tick.
const FAULTS: u32 = 100;

/// What a plugin's text is in a line of the instance. Each kind has its own window.
#[derive(Clone, Copy)]
pub enum Quote {
    /// The error of a call that failed.
    Fault,
    /// What a command says to the console and the operators, and what else the instance
    /// reports that a plugin asked for, such as a loaded world or a chat line.
    Report,
    /// A refusal or failure of something that a plugin asked for, which repeats its names.
    Refusal,
    /// The error in an alert to the operator, which other errors do not use up.
    Alert,
}

impl Quote {
    /// The window, after those of the plugin's own five levels, and its lines.
    fn window(self) -> (u8, u32) {
        match self {
            Self::Fault => (5, FAULTS),
            Self::Report => (6, LINES),
            Self::Refusal => (7, FAULTS),
            Self::Alert => (8, FAULTS),
        }
    }
}

/// The window of each plugin and level. The log is one for the process, and so are these.
static WINDOWS: Mutex<BTreeMap<(String, u8), Window>> = Mutex::new(BTreeMap::new());

/// Whether the plugin may write one more line in this window. The first that may not is
/// told as a warning.
fn admit(plugin: &str, window: u8, lines: u32) -> bool {
    // The counts stay usable after a panic elsewhere.
    let pass = WINDOWS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry((plugin.to_owned(), window))
        .or_default()
        .pass(SystemClock.now(), lines);
    if pass == Pass::FirstRefusal {
        let plugin = plugin.to_owned();
        in_turn(move || {
            tracing::warn!(
                plugin.id = %plugin,
                "the plugin writes too many log lines; some are left out"
            );
        });
    }
    pass == Pass::Yes
}

/// Whether the instance may write one more line of this kind for `plugin`. An empty name is
/// the instance itself, which has no limit. A line with several strings of a plugin asks
/// once and cuts each of them.
pub fn admits(plugin: impl Display, kind: Quote) -> bool {
    let plugin = plugin.to_string();
    let (window, lines) = kind.window();
    plugin.is_empty() || admit(&plugin, window, lines)
}

/// The text of `plugin` for a line of the instance, cut; `None` when the plugin is over its
/// lines, and the instance then leaves the line out.
pub fn quote(plugin: impl Display, kind: Quote, text: impl Display) -> Option<String> {
    admits(plugin, kind).then(|| cut(text))
}

/// As [`quote`], for a line that is also the instance's own: without a plugin, `text` is
/// whole.
pub fn quote_plugin<'a>(plugin: &str, kind: Quote, text: &'a str) -> Option<Cow<'a, str>> {
    if plugin.is_empty() {
        Some(Cow::Borrowed(text))
    } else {
        quote(plugin, kind, text).map(Cow::Owned)
    }
}

/// `text` cut as a plugin's own line is, for a line that cannot repeat without limit.
pub fn cut(text: impl Display) -> String {
    let text = text.to_string();
    let (kept, mark) = bounded(&text);
    format!("{kept}{mark}")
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
pub struct OwnAttributes(pub Vec<(String, Value)>);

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
pub fn with(plugin: impl Display, level: u8, message: &str, own: &OwnAttributes) {
    let plugin = plugin.to_string();
    if !admit(&plugin, level.min(4), LINES) {
        return;
    }
    let (message, cut) = bounded(message);
    let (message, own) = (message.to_owned(), own.0.clone());
    in_turn(move || write(&plugin, level, &message, cut, &OwnAttributes(own)));
}

fn write(plugin: &str, level: u8, message: &str, cut: &str, own: &OwnAttributes) {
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
