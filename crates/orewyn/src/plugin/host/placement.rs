//! The worlds where each plugin is enabled. A world list that is not allowed stops the
//! start, with a message that names the plugin and the reason.

use std::collections::BTreeMap;

use crate::config::PluginSettings;
use crate::model::WorldSet;
use crate::plugin::{Manifest, PluginId, WorldLists, WorldSelect};

use crate::plugin::host::error::BootError;

/// Decides the worlds of each enabled plugin.
///
/// # Errors
///
/// The first plugin whose `worlds` list is not allowed.
pub fn decide(
    manifests: &[Manifest],
    enabled: &[PluginId],
    settings: &PluginSettings,
    worlds: &WorldSet,
) -> Result<BTreeMap<PluginId, WorldSelect>, BootError> {
    let config = WorldLists::new(&settings.worlds).map_err(BootError::Config)?;
    let mut out = BTreeMap::new();
    for m in manifests.iter().filter(|m| enabled.contains(&m.id)) {
        if let Some(list) = config.worlds_of(&m.id) {
            for entry in list.iter().filter(|e| !e.ends_with('*')) {
                if worlds.get(entry).is_none() {
                    return Err(BootError::Worlds(format!(
                        "{}: the `worlds` entry `{entry}` matches no persistent world; use a prefix with `*` for temporary worlds",
                        m.id
                    )));
                }
            }
        } else if m.kind.is_extension() && !m.kind.is_foundation() {
            tracing::info!(
                plugin.id = %m.id,
                "the extension has no `worlds` list, so it runs in the default world only ({})",
                worlds.default
            );
        }
        out.insert(m.id.clone(), config.selection(m, &worlds.default));
    }
    Ok(out)
}
