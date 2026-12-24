//! Which regions join: those that share a group of connected sections.

use std::collections::BTreeMap;

use crate::model::{RegionKey, Section};

use super::components::Sets;

/// Regions and groups that end up as one region, before any split.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Joined {
    /// The old regions that join, lowest key first. Empty for a new region.
    pub(super) parts: Vec<RegionKey>,
    /// Indices of the groups of sections, in order.
    pub(super) groups: Vec<usize>,
}

/// The regions that own `s` or, failing that, those that own a section
/// within `buffer` of it. A group that moved a step from a region stays
/// part of that region; a group that jumped away owns nothing and opens a
/// new region.
fn owners_near(owner: &BTreeMap<Section, RegionKey>, s: Section, buffer: u32) -> Vec<RegionKey> {
    if let Some(k) = owner.get(&s) {
        return vec![*k];
    }
    let b = i32::try_from(buffer).unwrap_or(i32::MAX);
    // ponytail: scans (2 * buffer + 1)^2 neighbours for each new section; an index by row, when buffers are large.
    (-b..=b)
        .flat_map(|dx| (-b..=b).map(move |dz| (dx, dz)))
        .filter_map(|(dx, dz)| {
            owner.get(&Section {
                x: s.x.saturating_add(dx),
                z: s.z.saturating_add(dz),
            })
        })
        .copied()
        .collect()
}

/// Joins old regions that a group of connected sections touches. The
/// result is ordered by the lowest section of each joined region.
pub(super) fn join(
    owner: &BTreeMap<Section, RegionKey>,
    groups: &[Vec<Section>],
    buffer: u32,
) -> Vec<Joined> {
    let mut keys: Vec<RegionKey> = owner.values().copied().collect();
    keys.sort_unstable();
    keys.dedup();
    let index = |k: &RegionKey| keys.binary_search(k).ok();
    let mut sets = Sets::new(keys.len());
    let mut first_owner: Vec<Option<usize>> = Vec::with_capacity(groups.len());
    for g in groups {
        let mut first: Option<usize> = None;
        for s in g {
            for i in owners_near(owner, *s, buffer).iter().filter_map(index) {
                match first {
                    None => first = Some(i),
                    Some(f) => sets.union(f, i),
                }
            }
        }
        first_owner.push(first);
    }
    // Joined regions by the root of their set, or alone for a new region.
    let mut by_root: BTreeMap<usize, usize> = BTreeMap::new();
    let mut out: Vec<Joined> = Vec::new();
    for (g, first) in first_owner.iter().enumerate() {
        match first.map(|f| sets.find(f)) {
            None => out.push(Joined {
                parts: Vec::new(),
                groups: vec![g],
            }),
            Some(root) => {
                let at = *by_root.entry(root).or_insert_with(|| {
                    out.push(Joined {
                        parts: Vec::new(),
                        groups: Vec::new(),
                    });
                    out.len() - 1
                });
                if let Some(j) = out.get_mut(at) {
                    j.groups.push(g);
                }
            }
        }
    }
    for (i, key) in keys.iter().enumerate() {
        let root = sets.find(i);
        if let Some(j) = by_root.get(&root).and_then(|at| out.get_mut(*at)) {
            j.parts.push(*key);
        }
    }
    out
}
