//! Fills the plugin cache without a start
//! ([ADR-2781](../../../../../docs/adr/ADR-2781-a-command-fills-the-plugin-cache.md)).

use crate::config::PluginSettings;
use crate::plugin::host::compile;
use crate::plugin::host::compile_threads::Urgency;
use crate::plugin::host::discover::{Package, discover};
use crate::plugin::host::engine::HostEngine;
use crate::plugin::host::error::BootError;

/// Compiles every package of the plugin directory into the cache, as a start would, and
/// gives their number. Nothing of a package runs.
///
/// # Errors
///
/// There is no cache that can be written, a package cannot be read or does not compile, or
/// the code of one did not reach the cache.
pub fn precompile(settings: &PluginSettings) -> Result<usize, BootError> {
    let packages = discover(&settings.dir)?;
    let engine =
        HostEngine::new(1, &settings.cache_dir).map_err(|e| BootError::Engine(format!("{e:#}")))?;
    if engine.cache_dir().is_none() {
        return Err(BootError::Cache(
            "set `plugins.cache-dir` to a directory that only this user can write to".to_owned(),
        ));
    }
    let all: Vec<&Package> = packages.iter().collect();
    let before = engine.cache_answers();
    let built = compile::all(&engine, &all, Urgency::Start).map_err(BootError::Engine)?;
    let mut failed = Vec::new();
    for (package, built) in all.iter().zip(built) {
        built.log(&engine, &package.file);
        failed.extend(built.component.err());
    }
    if !failed.is_empty() {
        return Err(BootError::Cache(failed.join("; ")));
    }
    // Wasmtime goes on without the cache when it cannot write an entry.
    let kept = engine.cache_answers().saturating_sub(before);
    if kept < all.len() {
        return Err(BootError::Cache(format!(
            "{} of {} packages could not be written to it",
            all.len() - kept,
            all.len()
        )));
    }
    Ok(all.len())
}
