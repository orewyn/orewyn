//! Cycle detection and the hard dependents map.

use std::collections::{BTreeMap, BTreeSet};

use crate::plugin::error::GraphError;
use crate::plugin::graph::Providers;
use crate::plugin::id::PluginId;
use crate::plugin::manifest::Manifest;

type Edges = BTreeMap<PluginId, BTreeSet<PluginId>>;

/// Fails on a cycle. Returns, for each plugin, the plugins that require it.
pub(super) fn check(active: &[&Manifest], providers: &Providers) -> Result<Edges, GraphError> {
    // Every edge counts for cycles: a call cannot enter a plugin that is in a call.
    let mut calls: Edges = BTreeMap::new();
    let mut hard: Edges = BTreeMap::new();
    for m in active {
        let wants = m
            .requires
            .iter()
            .map(|(c, r)| (c, r, true))
            .chain(m.optional.iter().map(|(c, r)| (c, r, false)));
        for (contract, req, is_hard) in wants {
            let found = providers.get(contract).into_iter().flatten();
            for (provider, version) in found.filter(|(_, v)| req.matches(v)) {
                let _ = version;
                calls
                    .entry(m.id.clone())
                    .or_default()
                    .insert(provider.clone());
                if is_hard {
                    hard.entry(provider.clone())
                        .or_default()
                        .insert(m.id.clone());
                }
            }
        }
    }
    let mut done = BTreeSet::new();
    for m in active {
        let mut path = Vec::new();
        visit(&m.id, &calls, &mut done, &mut path)?;
    }
    Ok(hard)
}

fn visit(
    id: &PluginId,
    calls: &Edges,
    done: &mut BTreeSet<PluginId>,
    path: &mut Vec<PluginId>,
) -> Result<(), GraphError> {
    if let Some(at) = path.iter().position(|p| p == id) {
        let mut cycle: Vec<PluginId> = path[at..].to_vec();
        cycle.push(id.clone());
        return Err(GraphError::Cycle(cycle));
    }
    if done.contains(id) {
        return Ok(());
    }
    path.push(id.clone());
    for next in calls.get(id).into_iter().flatten() {
        visit(next, calls, done, path)?;
    }
    path.pop();
    done.insert(id.clone());
    Ok(())
}
