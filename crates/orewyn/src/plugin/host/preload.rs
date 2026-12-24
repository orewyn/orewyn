//! The data that is read before the first tick, so that no tick waits for it.

use std::sync::Arc;

use crate::kernel::Worlds;
use crate::kernel::path::PathStates;
use crate::plugin::PluginId;
use crate::plugin::host::events::PipelineSettings;

/// Reads the loot tables, the facts of blocks and items and the path data before the first tick
/// when a plugin may use them.
pub(crate) fn load_data(
    manifests: &[crate::plugin::Manifest],
    enabled: &[PluginId],
    worlds: &Worlds,
    pipeline: &PipelineSettings<'_>,
) {
    let wants = |permission: &str| {
        let mut on = manifests.iter().filter(|m| enabled.contains(&m.id));
        on.any(|m| m.permissions.request.contains(permission))
    };
    let loots = wants("host:loot/write") || wants("host:advancements/write");
    if let Some(loot) = pipeline.loot.as_ref().filter(|_| loots)
        && let Err(why) = loot.load()
    {
        tracing::error!("the loot tables were not read: {why}");
    }
    if let Some(facts) = pipeline
        .facts
        .as_ref()
        .filter(|_| wants("host:registry/read"))
        && let Err(why) = facts.load()
    {
        tracing::error!("the block and item facts were not read: {why}");
    }
    if wants("host:paths/find") {
        load_paths(&pipeline.path_report, worlds);
    }
}

fn load_paths(file: &std::path::Path, worlds: &Worlds) {
    let read = std::fs::read_to_string(file)
        .map_err(|e| e.to_string())
        .and_then(|text| PathStates::from_report(&text).map_err(|e| e.to_string()));
    match read {
        Ok(states) => worlds.set_path_states(Arc::new(states)),
        Err(why) => tracing::error!(
            "{}: {why}; plugins get no paths, run `cargo xtask extract-data`",
            file.display()
        ),
    }
}
