//! The events that plugins can subscribe to, and the host components.
//!
//! An event is defined by a sidecar file next to its WIT package
//! ([ADR-0035](../../../docs/adr/ADR-0035-the-sidecar-event-file.md)). The files of
//! the host are compiled in; a plugin carries the definitions of its own
//! events in its manifest.

mod def;
mod host;
mod parse;

pub use def::{CANCEL, DecisionKind, EventDef, FieldDef, FieldType, MergeRule, Timeout};
pub use host::{SIDECARS, host_events, read_only_calls};
pub(crate) use parse::{RawEvent, build_event};
pub use parse::{Sidecar, parse_sidecar};

/// The components that the host defines, with the size of each row in bytes.
pub const HOST_COMPONENTS: &[(&str, u32)] = &[
    ("host:player/profile", 32),
    ("host:player/connection", 80),
    ("host:player/world", 8),
    ("host:player/position", 40),
];

/// The permission that reads `host:player/*` components.
pub const PLAYERS_READ: &str = "host:players/read";
