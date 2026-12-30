//! The data that is read before the first tick, so that no tick waits for it.

use std::sync::Arc;

use crate::kernel::Worlds;
use crate::kernel::path::PathStates;
use crate::plugin::PluginId;
use crate::plugin::host::events::{PathData, PipelineSettings};

/// Reads the loot tables before the first tick, and, when a plugin may use them, the facts of
/// blocks and items and the path data.
pub(crate) fn load_data(
    manifests: &[Arc<crate::plugin::Manifest>],
    enabled: &[PluginId],
    worlds: &Worlds,
    pipeline: &PipelineSettings<'_>,
) {
    let wants = |permission: &str| {
        let mut on = manifests.iter().filter(|m| enabled.contains(&m.id));
        on.any(|m| m.permissions.request.contains(permission))
    };
    // Before the plugins start, which would else wait for the report to be parsed again.
    if let Some(paths) = pipeline
        .paths
        .as_ref()
        .filter(|_| wants("host:vanilla-data/read"))
    {
        pipeline.services.vanilla.set_blocks(&paths.blocks);
    }
    // Always: the first block that breaks would read them in its tick (ADR-0430).
    if let Some(loot) = &pipeline.loot {
        match loot.load() {
            Ok(()) => tracing::info!("the loot tables were read"),
            Err(why) => tracing::error!(exception.message = %why, "the loot tables were not read"),
        }
    }
    if let Some(facts) = pipeline
        .facts
        .as_ref()
        .filter(|_| wants("host:registry/read"))
        && let Err(why) = facts.load()
    {
        tracing::error!(exception.message = %why, "the block and item facts were not read");
    }
    if wants("host:paths/find") {
        load_paths(pipeline.paths.as_ref(), worlds);
    }
}

/// Reads the path data when a vanilla mob walks in one of the worlds, which [`load_data`]
/// does not see.
pub(crate) fn load_mob_paths<'a>(
    mut worlds_of_chunks: impl Iterator<Item = &'a crate::kernel::ChunkWorld>,
    data: Option<&PathData>,
    worlds: &Worlds,
) {
    if worlds_of_chunks.any(|w| w.providers.mobs.is_some()) {
        load_paths(data, worlds);
    }
}

fn load_paths(data: Option<&PathData>, worlds: &Worlds) {
    let Some(data) = data else {
        return;
    };
    let file = &data.report;
    let read = std::fs::read_to_string(file)
        .map_err(|e| e.to_string())
        .and_then(|text| {
            PathStates::from_report(&text, &data.blocks, &data.content.tags)
                .map_err(|e| e.to_string())
        });
    match read {
        Ok(states) => worlds.set_path_states(Arc::new(states)),
        Err(why) => tracing::error!(
            file.path = %file.display(),
            exception.message = %why,
            "plugins and mobs get no paths, run `cargo xtask extract-data`"
        ),
    }
}
