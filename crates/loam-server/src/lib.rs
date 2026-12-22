//! One Loam instance: the listener, one task per connection, and graceful
//! shutdown. The binary in `main.rs` adds the config file, logging and
//! signals; integration tests start an [`Instance`] in-process.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod accept;
mod admin;
mod command;
mod crash;
mod favicon;
mod first_party;
mod instance;
pub mod metrics;
mod operators;
mod rcon;
pub mod redact;
pub mod replay;
mod seed;
mod settings;
mod vanilla;
mod world_providers;

pub use command::{BuiltinCommands, CommandExecutor};
pub use crash::CrashReporter;
pub use instance::Instance;
pub use loam_plugin::Report;
pub use world_providers::WorldProviders;
