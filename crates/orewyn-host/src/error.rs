//! Why a plugin or the host could not start.

use crate::plugin::{GraphError, ManifestError};

/// Why the instance cannot start its plugins at all.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BootError {
    /// The plugin directory cannot be read.
    #[error("cannot read the plugin directory {dir}: {reason}")]
    Dir {
        /// The directory.
        dir: String,
        /// Why.
        reason: String,
    },
    /// A package has no valid manifest.
    #[error("{file}: {source}")]
    Manifest {
        /// The package file.
        file: String,
        /// The problem.
        source: ManifestError,
    },
    /// Two packages supply the same plugin ID.
    #[error("{plugin} is supplied twice: by {first} and by {second}")]
    Duplicate {
        /// The plugin ID.
        plugin: String,
        /// The first file.
        first: String,
        /// The second file.
        second: String,
    },
    /// A file of a plugin's folder cannot be read or is not valid.
    #[error("plugin folder, {path}: {reason}")]
    Folder {
        /// The file or folder.
        path: String,
        /// Why.
        reason: String,
    },
    /// A key of the plugin config is not a plugin ID.
    #[error("the plugin config: {0}")]
    Config(ManifestError),
    /// The dependency graph has a problem.
    #[error("{0}")]
    Graph(#[from] GraphError),
    /// A plugin that a world, a required check or the permissions need does not load.
    #[error("{by} needs {plugin}, which does not load: {reason}")]
    Needed {
        /// What needs it.
        by: &'static str,
        /// The plugin.
        plugin: String,
        /// Why.
        reason: String,
    },
    /// Plugins could fight over an event field.
    #[error("{0}plugins conflict; the conflict report above lists every one")]
    Conflicts(crate::plugin::Report),
    /// The worlds of a plugin are not allowed.
    #[error("{0}")]
    Worlds(String),
    /// Wasmtime refused the engine configuration.
    #[error("the plugin engine: {0}")]
    Engine(String),
    /// The plugin cache could not be filled.
    #[error("the plugin cache: {0}")]
    Cache(String),
    /// The kernel thread could not start.
    #[error("the kernel thread: {0}")]
    Kernel(String),
}
