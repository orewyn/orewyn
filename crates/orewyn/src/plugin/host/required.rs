//! The start stops when a plugin that a world of the config needs does not load: the instance
//! does not run without it
//! ([ADR i1702](../../../../../docs/adr/i1702-a-critical-plugin-is-never-stopped.md)).

use std::collections::BTreeSet;

use crate::plugin::{Manifest, PluginId, Resolved};

use crate::plugin::host::error::BootError;

/// The reason of a plugin that the config turns on without the permissions that it asks for.
const UNAPPROVED: &str = "permissions not approved";

/// Refuses a start in which a needed plugin does not load, or one that it requires.
/// `generators` are the plugins that the worlds of the config name.
pub(crate) fn check<'a>(
    manifests: &[Manifest],
    generators: impl Iterator<Item = &'a str>,
    graph: &Resolved,
    failed: &[(PluginId, String)],
) -> Result<(), BootError> {
    let claims = manifests.iter().filter(|m| !m.blocks.is_empty());
    let needed: BTreeSet<String> = generators
        .map(str::to_owned)
        .chain(claims.map(|m| m.id.to_string()))
        .collect();
    let unapproved = graph
        .disabled
        .iter()
        .filter(|d| d.reason.starts_with(UNAPPROVED))
        .map(|d| (&d.plugin, &d.reason));
    let lost = failed.iter().map(|(id, why)| (id, why)).chain(unapproved);
    for (id, why) in lost {
        let broken = graph
            .disabling(id)
            .into_iter()
            .find(|d| needed.contains(&d.to_string()));
        if let Some(broken) = broken {
            let reason = if &broken == id {
                why.clone()
            } else {
                format!("it needs {id}: {why}")
            };
            return Err(BootError::Needed {
                plugin: broken.to_string(),
                reason,
            });
        }
    }
    Ok(())
}
