//! What a reload leaves as it is: a critical plugin is never stopped while the instance runs,
//! so a toggle or a removed package of one applies at the next start
//! ([ADR i1702](../../../../../docs/adr/i1702-a-critical-plugin-is-never-stopped.md)). A new
//! version of its code still reloads.

use std::collections::{BTreeMap, BTreeSet};

use crate::plugin::PluginId;

use super::{Context, Live};
use crate::plugin::host::discover::Package;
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
        packages.push(old.clone());
    }
    Ok(())
}

/// Leaves a kept plugin on, or a native plugin off, whatever the config says now.
pub(super) fn running(ctx: &Context, live: &Live, off: &mut BTreeMap<PluginId, String>) {
    for id in kept(ctx, live) {
        let was_on = live.graph.enabled.contains(&id);
        // A lost approval refuses the whole set: nothing runs without what it was given.
        let unapproved = off.get(&id).is_some_and(|why| why.starts_with(UNAPPROVED));
        if was_on != off.contains_key(&id) || (was_on && unapproved) {
            continue;
        }
        let what = if live.natives.contains(&id) {
            "the native foundation"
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
}
