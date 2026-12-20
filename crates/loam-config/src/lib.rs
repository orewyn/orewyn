//! The Loam config file: TOML, parsed once into typed settings.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod create;
mod file;
mod keys;
mod plugins;
mod settings;
mod worlds;

pub use create::default_file_text;
pub use file::ConfigFile;
pub use keys::{KEYS, Key, default_of};
pub use plugins::{
    ApprovedFile, LimitsFile, PluginEntry, PluginLimits, PluginSettings, PluginTable, PluginsFile,
};
pub use settings::{Compression, Config, ConfigError, Mode};
pub use worlds::{FALLBACK_WORLD, WorldDef, WorldSettings, WorldTable, WorldsFile, valid_world_id};
