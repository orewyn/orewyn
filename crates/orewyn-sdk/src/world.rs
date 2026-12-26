//! The generated bindings of the world that the plugin is built against.
//!
//! Hidden from the docs: the SDK wraps every type of it, and plugin code
//! does not name them.

#[cfg(all(not(orewyn_custom_world), feature = "block-plugin"))]
pub use orewyn_shared::guest::block_plugin::*;
#[cfg(all(
    not(orewyn_custom_world),
    feature = "extension",
    not(any(
        feature = "logging-extension",
        feature = "world-plugin",
        feature = "stateful-world-plugin",
        feature = "block-plugin"
    ))
))]
pub use orewyn_shared::guest::extension::*;
#[cfg(all(
    not(orewyn_custom_world),
    feature = "logging-extension",
    not(any(
        feature = "world-plugin",
        feature = "stateful-world-plugin",
        feature = "block-plugin"
    ))
))]
pub use orewyn_shared::guest::logging_extension::*;
#[cfg(all(
    not(orewyn_custom_world),
    feature = "stateful-world-plugin",
    not(feature = "block-plugin")
))]
pub use orewyn_shared::guest::stateful_world_plugin::*;
#[cfg(all(
    not(orewyn_custom_world),
    feature = "world-plugin",
    not(any(feature = "stateful-world-plugin", feature = "block-plugin"))
))]
pub use orewyn_shared::guest::world_plugin::*;

// A plugin with its own WIT: `cargo orewyn build` wrote the bindings of its
// world into `target/orewyn/bindings/` and named the folder in `OREWYN_BINDINGS`.
#[cfg(orewyn_custom_world)]
include!(concat!(env!("OREWYN_BINDINGS"), "/world.rs"));
