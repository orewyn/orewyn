//! Which plugins can reach each other through contracts.

use std::collections::{BTreeMap, BTreeSet};

use crate::plugin::PluginId;

use crate::kernel::tick::State;

fn find(parent: &BTreeMap<PluginId, PluginId>, id: &PluginId) -> PluginId {
    let mut at = id.clone();
    while let Some(p) = parent.get(&at).filter(|p| **p != at).cloned() {
        at = p;
    }
    at
}

/// The groups of the
/// graph of `requires`, `optional` and `provides`. One number for each plugin.
// complexity: 21, from before the limit (#1446)
pub(crate) fn components(manifests: &[&crate::plugin::Manifest]) -> BTreeMap<PluginId, usize> {
    let mut parent: BTreeMap<PluginId, PluginId> = BTreeMap::new();
    for m in manifests {
        parent.insert(m.id.clone(), m.id.clone());
    }
    let mut provider: BTreeMap<&str, &PluginId> = BTreeMap::new();
    for m in manifests {
        for c in m.provides.keys() {
            provider.insert(c.as_str(), &m.id);
        }
    }
    for m in manifests {
        for c in m.requires.keys().chain(m.optional.keys()) {
            if let Some(p) = provider.get(c.as_str()) {
                let (a, b) = (find(&parent, &m.id), find(&parent, p));
                if a != b {
                    let (low, high) = if a < b { (a, b) } else { (b, a) };
                    parent.insert(high, low);
                }
            }
        }
    }
    let ids: Vec<PluginId> = parent.keys().cloned().collect();
    let mut numbers: BTreeMap<PluginId, usize> = BTreeMap::new();
    let mut out = BTreeMap::new();
    for id in ids {
        let root = find(&parent, &id);
        let next = numbers.len();
        let n = *numbers.entry(root).or_insert(next);
        out.insert(id, n);
    }
    out
}

impl State {
    /// Components that hold a copy that is not at region scope, next to a
    /// plugin that runs at region scope: their region copies run in one lane.
    pub(super) fn impure_components(&self) -> BTreeSet<usize> {
        let mut region = BTreeSet::new();
        let mut other = BTreeSet::new();
        for s in &self.slots {
            let c = self.components.get(s.id()).copied().unwrap_or(usize::MAX);
            if s.region.is_some() {
                region.insert(c);
            } else {
                other.insert(c);
            }
        }
        for wp in &self.world_plugins {
            let c = self
                .components
                .get(&wp.manifest.id)
                .copied()
                .unwrap_or(usize::MAX);
            if wp.scope == crate::plugin::Scope::Region {
                region.insert(c);
            } else {
                other.insert(c);
            }
        }
        region.intersection(&other).copied().collect()
    }
}
