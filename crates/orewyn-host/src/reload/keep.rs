//! What a reload leaves as it is: a critical plugin is never stopped while the instance runs,
//! so a toggle or a removed package of one applies at the next start
//! ([ADR-0592](../../../../../docs/adr/ADR-0592-a-critical-plugin-is-never-stopped.md)). A new
//! version of its code still reloads.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::config::PluginSettings;
use crate::plugin::{Manifest, PluginId};

use super::{Context, Live};
use crate::plugin::host::discover::Package;
use crate::plugin::host::error::BootError;
use crate::plugin::host::plan::unapproved;
use crate::plugin::host::required::UNAPPROVED;

/// The plugins that a reload does not stop: the critical ones, and every native plugin, on or
/// off.
fn kept(ctx: &Context, live: &Live) -> BTreeSet<PluginId> {
    let mut kept: BTreeSet<PluginId> = ctx.worlds.critical().into_keys().collect();
    kept.extend(live.natives.iter().cloned());
    kept
}

/// Puts the package of a kept plugin back when it was removed.
pub(super) fn packages(
    ctx: &Context,
    live: &Live,
    packages: &mut Vec<Package>,
    settings: &mut PluginSettings,
) -> Result<(), String> {
    let has = |packages: &[Package], id: &PluginId| {
        packages
            .iter()
            .any(|p| p.manifests.iter().any(|m| &m.id == id))
    };
    for id in kept(ctx, live) {
        if live.natives.contains(&id) || has(packages, &id) {
            continue;
        }
        let Some(old) = live
            .files
            .values()
            .find(|p| p.manifests.iter().any(|m| m.id == id))
        else {
            continue;
        };
        if packages.iter().any(|p| p.file == old.file) {
            return Err(format!(
                "{} no longer holds {id}, which is never stopped; restart the instance to remove it",
                old.file
            ));
        }
        tracing::warn!(
            plugin.id = %id,
            "the package of {id} is gone; it is never stopped, so this applies at the next start"
        );
        // Its code cannot be read again, so no new limits can start a new copy of it.
        for m in &old.manifests {
            let id = m.id.to_string();
            if live.settings.raised.contains(&id) {
                settings.raised.insert(id);
            } else {
                settings.raised.remove(&id);
            }
        }
        packages.push(old.clone());
    }
    Ok(())
}

/// Leaves a kept plugin on, or a native plugin off, whatever the config says now.
pub(super) fn running(
    ctx: &Context,
    live: &Live,
    manifests: &[Arc<Manifest>],
    settings: &PluginSettings,
    off: &mut BTreeMap<PluginId, String>,
) -> Result<(), BootError> {
    for id in kept(ctx, live) {
        let was_on = live.graph.enabled.contains(&id);
        // A lost approval refuses the whole set: nothing runs without what it was given.
        // Whatever turns the plugin off, it would stay on, so its approvals still count.
        if let Some(m) = manifests.iter().find(|m| was_on && m.id == id) {
            let missing = unapproved(m, settings)?;
            if !missing.is_empty() {
                off.insert(id, format!("{UNAPPROVED}: {}", missing.join(", ")));
                continue;
            }
        }
        if was_on != off.contains_key(&id) {
            continue;
        }
        let what = if live.natives.contains(&id) {
            "the native plugin"
        } else {
            "the plugin in use"
        };
        tracing::warn!(
            plugin.id = %id,
            "the config changes {what} {id}, which changes only with a restart, so this applies at the next start"
        );
        if was_on {
            off.remove(&id);
        } else {
            off.insert(
                id,
                "turned off at the start; a change applies at the next start".to_owned(),
            );
        }
    }
    Ok(())
}
