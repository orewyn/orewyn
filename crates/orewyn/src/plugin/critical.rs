//! Which plugins are critical: those whose behaviour a loaded world uses. Nothing turns one off
//! while the instance runs
//! ([ADR-0592](../../../../docs/adr/ADR-0592-a-critical-plugin-is-never-stopped.md)).

use std::collections::BTreeMap;

use crate::plugin::{Manifest, PluginId, Resolved};

/// The critical plugins of a set that runs, each with what makes it so.
///
/// `provides` names, for each plugin that a loaded world takes an engine contract from, what it
/// does there. A claim on blocks or stations is in use whenever a world is loaded. Every plugin
/// that a critical one requires is critical too, because it would stop with it.
#[must_use]
pub fn critical<'a>(
    graph: &Resolved,
    manifests: impl IntoIterator<Item = &'a Manifest>,
    provides: &BTreeMap<PluginId, String>,
) -> BTreeMap<PluginId, String> {
    let mut used: BTreeMap<PluginId, String> = manifests
        .into_iter()
        .filter(|m| !m.blocks.is_empty())
        .map(|m| (m.id.clone(), "claims blocks".to_owned()))
        .collect();
    used.extend(provides.clone());
    used.retain(|id, _| graph.enabled.contains(id));
    let mut out = BTreeMap::new();
    for id in &graph.enabled {
        let needed_by = graph
            .disabling(id)
            .into_iter()
            .find(|d| used.contains_key(d));
        if let Some(why) = used.get(id) {
            out.insert(id.clone(), why.clone());
        } else if let Some(by) = needed_by {
            out.insert(id.clone(), format!("{by} requires it"));
        }
    }
    out
}
