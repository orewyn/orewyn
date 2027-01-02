//! One Orewyn instance: the listener, one task per connection, and graceful
//! shutdown. The binary in `main.rs` adds the config file, logging and
//! signals; integration tests start an [`Instance`] in-process.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod admin;
mod advancements;
mod backup;
mod beside;
mod cluster;
mod commands;
mod config_watch;
pub mod convert;
mod crash;
mod data_packs;
mod directory;
mod export;
mod facts;
mod first_party;
mod folder_watch;
mod functions;
#[cfg(any(test, feature = "fuzz"))]
pub mod fuzz;
mod game_tests;
mod guard;
mod hardcore;
mod health;
mod http_endpoint;
mod item_data;
#[cfg(feature = "java")]
mod java;
mod local_host;
pub mod logging;
mod management;
pub mod metrics;
mod mobs;
pub mod otlp;
mod pack_reload;
mod player_store;
mod plugin_check;
mod plugin_fetch;
mod plugin_http;
mod portal_links;
mod precompile;
mod pregen_file;
mod prepared;
mod rcon;
pub mod redact;
pub mod replay;
mod running;
mod secret_files;
mod seed;
mod server_properties_log;
mod settings;
mod spawning;
mod tagged;
mod templates;
mod upgrade;
mod vanilla;
mod watchdog;
mod world_preset;
mod world_providers;

pub use crate::plugin::Report;
pub use backup::{Parts, restore_backup, restore_parts};
pub use cluster::{
    Claim, Delivery, Outbox, Proxy, Service, ServiceStorage, WriteId, open_service_storage,
    protocol,
};
pub use crash::CrashReporter;
pub use plugin_check::check_plugin_data;
pub use precompile::compile_plugins;
pub use running::{Completer, Instance};
pub use secret_files::warn_readable_secrets;
pub use server_properties_log::log_server_properties;
pub use upgrade::{Upgraded, upgrade_world};
pub use world_providers::WorldProviders;
