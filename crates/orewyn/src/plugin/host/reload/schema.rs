//! Component schema checks of a reload set: versions, layouts, readers,
//! migrations and dropped components
//! ([ADR-0063](../../../../docs/adr/ADR-0063-component-versions-and-the-reader-rule.md)).

use std::collections::BTreeSet;

use crate::plugin::{Manifest, PluginId};

use super::Live;

/// Refuses a set that would break a component that runs or that a reader reads.
pub(super) fn check(
    live: &Live,
    manifests: &[Manifest],
    enabled: &BTreeSet<PluginId>,
) -> Result<(), String> {
    let now: Vec<&Manifest> = manifests
        .iter()
        .filter(|m| enabled.contains(&m.id) && !live.natives.contains(&m.id))
        .collect();
    for m in &now {
        let Some(old) = live.manifests.iter().find(|o| o.id == m.id) else {
            continue;
        };
        defined(m, old)?;
        for name in old.components.keys() {
            if m.components.contains_key(name) {
                continue;
            }
            if !m.dropped.contains(name) {
                return Err(format!(
                    "{} no longer defines {name}; list it in dropped-components or keep it",
                    m.id
                ));
            }
        }
    }
    readers(live, manifests, enabled)
}

/// One plugin's components against the version that runs.
fn defined(m: &Manifest, old: &Manifest) -> Result<(), String> {
    for (name, def) in &m.components {
        let Some(was) = old.components.get(name) else {
            continue;
        };
        let id = &m.id;
        if def.version < was.version {
            return Err(format!(
                "{id}: component {name} goes from version {} to {}; a reload cannot lower a schema version",
                was.version, def.version
            ));
        }
        if def.version == was.version && def.size != was.size {
            return Err(format!(
                "{id}: component {name} changes its layout ({} to {} bytes a row) without a higher version",
                was.size, def.size
            ));
        }
        if def.version > was.version && !def.migrates_from.contains(&was.version) {
            return Err(format!(
                "{id}: component {name} is at version {} and the new version {} does not migrate from it; add {} to migrates-from",
                was.version, def.version, was.version
            ));
        }
    }
    Ok(())
}

/// Every plugin that reads a component reads the version that it will be at,
/// and nobody reads a component that goes.
fn readers(
    live: &Live,
    manifests: &[Manifest],
    enabled: &BTreeSet<PluginId>,
) -> Result<(), String> {
    let running: Vec<&Manifest> = manifests
        .iter()
        .filter(|m| enabled.contains(&m.id) && !live.natives.contains(&m.id))
        .collect();
    for reader in &running {
        for (query, q) in &reader.queries {
            for component in &q.read {
                let owner = running
                    .iter()
                    .find(|m| m.components.contains_key(component));
                let was = live
                    .manifests
                    .iter()
                    .find_map(|m| m.components.get(component));
                let (Some(owner), Some(was)) = (owner, was) else {
                    if was.is_some() && owner.is_none() {
                        return Err(format!(
                            "{} reads {component} in query `{query}`, which no plugin defines any more",
                            reader.id
                        ));
                    }
                    continue;
                };
                let Some(def) = owner.components.get(component) else {
                    continue;
                };
                let declared = q.read_versions.get(component).copied().unwrap_or(1);
                if def.version != was.version && declared != def.version && owner.id != reader.id {
                    return Err(format!(
                        "{} reads {component} at version {declared}, and {} moves it to version {}; \
                         put the reader in the same set with `read-versions` at {}",
                        reader.id, owner.id, def.version, def.version
                    ));
                }
            }
        }
    }
    Ok(())
}
