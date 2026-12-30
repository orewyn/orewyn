//! Which plugins can reach each other through contracts.

use std::collections::BTreeMap;

use orewyn_contracts::PluginId;

fn find(parent: &BTreeMap<PluginId, PluginId>, id: &PluginId) -> PluginId {
    let mut at = id.clone();
    while let Some(p) = parent.get(&at).filter(|p| **p != at).cloned() {
        at = p;
    }
    at
}

/// Puts the groups of `a` and `b` together, under the lower of their two roots.
fn join(parent: &mut BTreeMap<PluginId, PluginId>, a: &PluginId, b: &PluginId) {
    let (a, b) = (find(parent, a), find(parent, b));
    if a != b {
        let (low, high) = if a < b { (a, b) } else { (b, a) };
        parent.insert(high, low);
    }
}

/// The groups of the
/// graph of `requires`, `optional` and `provides`. One number for each plugin.
pub(crate) fn components(manifests: &[&orewyn_contracts::Manifest]) -> BTreeMap<PluginId, usize> {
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
                join(&mut parent, &m.id, p);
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
