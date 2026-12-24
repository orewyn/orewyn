//! One orewyn instance: the listener, one task per connection, and graceful
//! shutdown. The binary in `main.rs` adds the config file, logging and
//! signals; integration tests start an [`Instance`] in-process.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod admin;
mod cluster;
mod commands;
pub mod convert;
mod crash;
mod export;
mod facts;
mod favicon;
mod first_party;
mod forwarding;
mod greeting;
mod guard;
mod item_data;
mod management;
pub mod metrics;
mod player_store;
mod plugin_http;
mod portal_links;
mod query;
mod rcon;
pub mod redact;
pub mod replay;
mod running;
mod seed;
mod settings;
mod templates;
mod upgrade;
mod vanilla;
mod world_preset;
mod world_providers;

pub use crate::plugin::Report;
pub use cluster::Proxy;
pub use crash::CrashReporter;
pub use running::{Completer, Instance};
pub use upgrade::{Upgraded, upgrade_world};
pub use world_providers::WorldProviders;
