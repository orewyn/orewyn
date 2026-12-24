//! The data that is read before the first tick, so that no tick waits for it.

use crate::plugin::PluginId;
use crate::plugin::host::events::PipelineSettings;

/// Reads the loot tables and the facts of blocks and items before the first tick when a plugin
/// may use them.
pub(crate) fn load_data(
    manifests: &[crate::plugin::Manifest],
    enabled: &[PluginId],
    pipeline: &PipelineSettings<'_>,
) {
    let wants = |permission: &str| {
        let mut on = manifests.iter().filter(|m| enabled.contains(&m.id));
        on.any(|m| m.permissions.request.contains(permission))
    };
    if let Some(loot) = pipeline.loot.as_ref().filter(|_| wants("host:loot/write"))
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
}
