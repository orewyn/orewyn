//! One Loam instance: the listener, one task per connection, and graceful
//! shutdown. The binary in `main.rs` adds the config file, logging and
//! signals; integration tests start an [`Instance`] in-process.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod favicon;
mod instance;
pub mod metrics;
pub mod replay;
mod vanilla;

pub use instance::Instance;
pub use loam_plugin::Report;
