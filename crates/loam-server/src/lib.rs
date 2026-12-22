//! One Loam instance: the listener, one task per connection, and graceful
//! shutdown. The binary in `main.rs` adds the config file, logging and
//! signals; integration tests start an [`Instance`] in-process.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod commands;
pub mod convert;
mod favicon;
mod first_party;
mod forwarding;
mod instance;
mod item_data;
pub mod metrics;
mod player_store;
pub mod replay;
mod seed;
mod settings;
mod templates;
mod upgrade;
mod vanilla;
mod world_providers;

pub use instance::Instance;
pub use loam_plugin::Report;
pub use upgrade::{Upgraded, upgrade_world};
pub use world_providers::WorldProviders;
