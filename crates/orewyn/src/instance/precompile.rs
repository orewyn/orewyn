//! `orewyn compile`: the plugin cache is filled before the start that reads it.

use crate::config::Config;
use crate::plugin::host::BootError;

/// Compiles every plugin package of `config` into its `plugins.cache-dir`, without a world,
/// and gives their number.
///
/// # Errors
///
/// See [`crate::plugin::host::precompile`].
pub fn compile_plugins(config: &Config) -> Result<usize, BootError> {
    crate::plugin::host::precompile(&config.plugins)
}
