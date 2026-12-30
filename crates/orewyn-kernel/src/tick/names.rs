//! The names of the events that the tick raises.

/// The status ping event.
pub const PING: &str = "orewyn:status/ping";
/// The login event.
pub const LOGIN: &str = "orewyn:player/login";
/// Asks a proxy's plugins about a move.
pub const SWITCH: &str = "orewyn:player/switch";
/// The join event.
pub const JOIN: &str = "orewyn:player/join";
/// The event that asks plugins for their loot table edits.
pub const LOOT_LOAD: &str = "orewyn:loot/load";
/// Raised when the recipes are ready for edits.
pub const RECIPE_LOAD: &str = "orewyn:recipe/load";
/// The tick, as an event that plugins subscribe to.
pub const TICK: &str = "orewyn:instance/tick";
