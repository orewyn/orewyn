//! The Orewyn config file: TOML, parsed once into typed settings.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::indexing_slicing, clippy::string_slice)]

// The modules keep the paths they had in `orewyn`.
use crate as config;
use orewyn_model::{secret, toml_error};

mod admin;
mod backup;
mod changed;
mod chat;
mod cluster;
mod commands;
mod create;
mod database;
mod defaults;
mod error;
mod events;
mod file;
mod forwarding;
mod health;
mod http;
mod import;
mod join;
mod keys;
mod limits;
mod log;
mod management;
mod network;
mod otlp;
pub mod play;
mod plugin_values;
mod plugins;
mod preset;
mod proxy_protocol;
mod query;
mod region_compression;
mod regions;
mod reload;
mod replay;
mod secrets;
mod server_properties;
mod service;
mod sessions;
mod settings;
mod templates;
mod upgrade;
mod world_table;
mod worlds;

pub use admin::{MetricsFile, RconFile, RconSettings};
pub use backup::{BackupFile, BackupSettings};
pub use changed::changed_keys;
pub use chat::ChatSigning;
pub use cluster::{Cluster, ClusterFile, ExternalFile, InstanceMode, Member};
pub use commands::{BroadcastToOps, CommandsFile};
pub use create::default_file_text;
pub use database::{DatabaseFile, DatabaseSettings, NamespaceFile};
pub use defaults::{Key, default_of};
pub use events::{EventSettings, EventsFile, InspectorFile};
pub use file::ConfigFile;
pub use forwarding::{Forwarding, ForwardingFile, ForwardingMode};
pub use health::{HealthFile, HealthSettings};
pub use http::{HttpFile, HttpSettings};
pub use import::{Imported, eula_accepted, import};
pub use join::check_links;
pub use join::{ConductSettings, JoinFile, JoinSettings, PackFile, PackSettings};
pub use join::{check_pack_sha1, check_pack_url};
pub use keys::KEYS;
pub use limits::{LimitsFile, PluginLimits};
pub use log::{LogColor, LogFile, LogLevel, LogSettings};
pub use management::{
    ManagementFile, ManagementSettings, SECRET_LENGTH, TlsFiles, is_management_secret,
};
pub use network::is_loopback;
pub use network::{Compression, ProxyConnections};
pub use otlp::{OtlpFile, OtlpProtocol, OtlpSettings};
pub use plugin_values::{SETTINGS_FILES, add_key, plugin_tree, plugin_values, settings_file};
pub use plugins::{
    ApprovedFile, Gone, Hosts, PluginEntry, PluginSettings, PluginTable, PluginsFile,
};
pub use preset::{FlatTable, PRESETS};
pub use query::QueryFile;
pub use region_compression::RegionCompression;
pub use regions::{RegionSettings, RegionsFile, TickFile};
pub use reload::{ReloadFile, ReloadSettings};
pub use replay::{ReplayFile, ReplaySettings};
pub use secrets::write_private;
pub use server_properties::ServerProperties;
pub use service::{ServiceFile, ServiceSettings};
pub use settings::{Config, ConfigError, Mode};
pub use templates::{TemplateDef, TemplateSettings, TemplateTable, TemplatesFile};
pub use upgrade::CONFIG_VERSION;
/// The plugin that generates the worlds of vanilla.
pub const FALLOW_GENERATOR: &str = "fallow:world-gen";
/// The plugin that runs the mobs of vanilla.
pub const FALLOW_MOBS: &str = "fallow:mobs";

pub use world_table::{
    DIMENSION_TYPES, FALLBACK_SPAWN, FLAT_GENERATOR, OVERWORLD, WorldDef, WorldTable,
};
pub use worlds::{FALLBACK_WORLD, WorldSettings, WorldsFile, valid_world_id};
