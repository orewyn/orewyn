//! The generated bindings of the world that the plugin is built against.
//!
//! Hidden from the docs: the SDK wraps every type of it, and plugin code
//! does not name them.

#[cfg(all(
    not(loam_custom_world),
    feature = "extension",
    not(any(
        feature = "logging-extension",
        feature = "world-plugin",
        feature = "scoped-plugin"
    ))
))]
pub use loam_guest::extension::*;
#[cfg(all(
    not(loam_custom_world),
    feature = "logging-extension",
    not(any(feature = "world-plugin", feature = "scoped-plugin"))
))]
pub use loam_guest::logging_extension::*;
#[cfg(all(not(loam_custom_world), feature = "scoped-plugin"))]
pub use loam_guest::scoped_plugin::*;
#[cfg(all(
    not(loam_custom_world),
    feature = "world-plugin",
    not(feature = "scoped-plugin")
))]
pub use loam_guest::world_plugin::*;

/// A plugin with its own WIT: `cargo loam build` wrote the bindings of its
/// world into `target/loam/bindings/` and named the folder in `LOAM_BINDINGS`.
#[cfg(loam_custom_world)]
include!(concat!(env!("LOAM_BINDINGS"), "/world.rs"));
