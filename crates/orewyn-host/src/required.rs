//! The start stops when a plugin that a world of the config needs does not load, or one that
//! makes a required check or sets permissions: the instance does not run without it
//! ([ADR-0592](../../../docs/adr/ADR-0592-a-critical-plugin-is-never-stopped.md),
//! [ADR-3521](../../../docs/adr/ADR-3521-a-required-check-refuses-what-it-did-not-answer-about.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::plugin::{Manifest, PluginId, Resolved};

use crate::plugin::host::error::BootError;

/// The reason of a plugin that the config turns on without the permissions that it asks for.
pub(crate) const UNAPPROVED: &str = "permissions not approved";
/// The reasons of a plugin that the admin chose not to run here.
const CHOSEN: [&str; 2] = ["turned off", "it runs only in"];

/// Refuses a start in which a needed plugin does not load, or one that it requires.
/// `generators` are the plugins that the worlds of the config name.
pub(crate) fn check<'a>(
    manifests: &[Arc<Manifest>],
    generators: impl Iterator<Item = &'a str>,
    graph: &Resolved,
    failed: &[(PluginId, String)],
) -> Result<(), BootError> {
    let claims = manifests
        .iter()
        .filter(|m| !m.blocks.is_empty() || !m.items.is_empty());
    let checks = manifests.iter().filter(|m| m.has_required_check());
    let permits = manifests.iter().filter(|m| m.sets_permissions());
    // Each needed plugin with what needs it.
    let mut needed: BTreeMap<String, &'static str> = checks
        .map(|m| (m.id.to_string(), "a required check"))
        .collect();
    needed.extend(permits.map(|m| (m.id.to_string(), "setting permissions")));
    needed.extend(claims.map(|m| (m.id.to_string(), "a world")));
    needed.extend(generators.map(|g| (g.to_owned(), "a world")));
    for (id, why) in failed {
        let broken = graph
            .disabling(id)
            .into_iter()
            .find_map(|d| needed.get(&d.to_string()).map(|by| (d, *by)));
        if let Some((broken, by)) = broken {
            return Err(refused((&broken, by), id, why));
        }
    }
    for m in manifests {
        let Some(by) = needed.get(&m.id.to_string()) else {
            continue;
        };
        if let Some((id, why)) = unapproved(&m.id, manifests, graph, &mut BTreeSet::new()) {
            return Err(refused((&m.id, by), id, why));
        }
    }
    Ok(())
}

fn refused((needed, by): (&PluginId, &'static str), cause: &PluginId, why: &str) -> BootError {
    let reason = if needed == cause {
        why.to_owned()
    } else {
        format!("it needs {cause}: {why}")
    };
    BootError::Needed {
        by,
        plugin: needed.to_string(),
        reason,
    }
}

/// The missing approval that keeps `id` off: its own, or one of a plugin that it requires.
/// `None` for a plugin that runs, and for one that the config turns off.
fn unapproved<'a>(
    id: &PluginId,
    manifests: &[Arc<Manifest>],
    graph: &'a Resolved,
    seen: &mut BTreeSet<PluginId>,
) -> Option<(&'a PluginId, &'a str)> {
    let off = graph.disabled.iter().find(|d| &d.plugin == id)?;
    if off.reason.starts_with(UNAPPROVED) {
        return Some((&off.plugin, &off.reason));
    }
    if CHOSEN.iter().any(|c| off.reason.starts_with(c)) || !seen.insert(id.clone()) {
        return None;
    }
    let requires = &manifests.iter().find(|m| &m.id == id)?.requires;
    manifests
        .iter()
        .filter(|m| requires.keys().any(|c| m.provides.contains_key(c)))
        .find_map(|m| unapproved(&m.id, manifests, graph, seen))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::{ContractCatalog, resolve};

    struct Catalog;

    impl ContractCatalog for Catalog {
        fn exclusive(&self, _: &str) -> Option<bool> {
            Some(true)
        }
    }

    #[test]
    fn a_claim_that_an_unapproved_requirement_keeps_off_stops_the_start() {
        let parse = |text: &str| Manifest::parse(text).map_err(|e| e.to_string());
        let claim = parse(
            "id = \"a:claim\"\nversion = \"1.0.0\"\n\
             [requires]\n\"test:greeter/api\" = \"^1\"\n\
             [permissions]\nrequest = [\"host:blocks/behaviour\"]\n\
             [blocks]\n\"minecraft:wheat\" = [\"random-tick\"]\n",
        )
        .unwrap();
        let provider = parse(
            "id = \"a:provider\"\nversion = \"1.0.0\"\n\
             [provides]\n\"test:greeter/api\" = \"1\"\n",
        )
        .unwrap();
        let all = [claim.into(), Arc::new(provider.clone())];
        let why = format!("{UNAPPROVED}: host:log/write");
        let off = BTreeMap::from([(provider.id, why)]);
        let graph = resolve(&all, &off, &Catalog).unwrap();
        let error = check(&all, std::iter::empty(), &graph, &[]).unwrap_err();
        assert!(error.to_string().contains("a:claim"), "{error}");
    }
}
