//! Which plugins must wait for which: those that can reach a common plugin.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::plugin::{Manifest, PluginId, Resolved};

/// What a start can change: a plugin, or the shared database (`None`).
type Reach<'a> = BTreeSet<Option<&'a PluginId>>;

/// For each enabled plugin, by its place, the earlier ones that start before it: those
/// that share a plugin that both can call, directly or through others, or the database. A
/// start then sees what it saw when the plugins started one by one.
pub(super) fn waits(graph: &Resolved, manifests: &[Arc<Manifest>]) -> Vec<BTreeSet<usize>> {
    let by_id: BTreeMap<&PluginId, &Manifest> = manifests.iter().map(|m| (&m.id, &**m)).collect();
    let reaches: Vec<Reach<'_>> = graph
        .enabled
        .iter()
        .map(|id| reach(id, graph, &by_id))
        .collect();
    reaches
        .iter()
        .enumerate()
        .map(|(i, mine)| {
            let earlier = reaches.iter().take(i).enumerate();
            earlier
                .filter(|(_, other)| !mine.is_disjoint(other))
                .map(|(j, _)| j)
                .collect()
        })
        .collect()
}

fn reach<'a>(
    id: &'a PluginId,
    graph: &'a Resolved,
    manifests: &BTreeMap<&PluginId, &'a Manifest>,
) -> Reach<'a> {
    let mut reach = Reach::new();
    let mut todo = vec![id];
    while let Some(next) = todo.pop() {
        if !reach.insert(Some(next)) {
            continue;
        }
        let Some(m) = manifests.get(next) else {
            continue;
        };
        if m.permissions.request.contains("host:database/use") {
            reach.insert(None);
        }
        let used = m.requires.keys().chain(m.optional.keys());
        todo.extend(used.filter_map(|c| graph.providers.get(c)).flatten());
    }
    reach
}

#[cfg(test)]
mod tests;
