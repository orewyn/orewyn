//! Plugins: what is known about them without running them, from the crate
//! `orewyn-contracts`, and the host that runs them.

#[cfg(feature = "instance")]
pub use orewyn_host as host;

pub use orewyn_contracts::*;
