//! The Loam config file: TOML, parsed once into typed settings.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod admin;
mod all_keys;
mod create;
mod events;
mod file;
mod keys;
mod limits;
mod plugin_values;
mod plugins;
mod regions;
mod reload;
mod replay;
mod settings;
mod world_table;
mod worlds;

pub use admin::{MetricsFile, RconFile, RconSettings};
pub use all_keys::{KEYS, default_of};
pub use create::default_file_text;
pub use events::{EventSettings, EventsFile, InspectorFile};
pub use file::ConfigFile;
pub use keys::Key;
pub use limits::{LimitsFile, PluginLimits};
pub use plugins::{ApprovedFile, PluginEntry, PluginSettings, PluginTable, PluginsFile, Preset};
pub use regions::{RegionSettings, RegionsFile, TickFile};
pub use reload::{ReloadFile, ReloadSettings};
pub use replay::{ReplayFile, ReplaySettings};
pub use settings::{Compression, Config, ConfigError, Mode};
pub use world_table::{DIMENSION_TYPES, FALLBACK_SPAWN, OVERWORLD, WorldDef, WorldTable};
pub use worlds::{FALLBACK_WORLD, WorldSettings, WorldsFile, valid_world_id};
