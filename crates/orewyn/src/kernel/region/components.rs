//! Connected groups of active sections.

use std::collections::BTreeSet;

use crate::model::Section;

/// A union-find over indices.
pub(super) struct Sets {
    parent: Vec<usize>,
}

impl Sets {
    pub(super) fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    pub(super) fn find(&mut self, mut i: usize) -> usize {
        while let Some(&p) = self.parent.get(i) {
            if p == i {
                break;
            }
            let grand = self.parent.get(p).copied().unwrap_or(p);
            if let Some(slot) = self.parent.get_mut(i) {
                *slot = grand;
            }
            i = grand;
        }
        i
    }

    /// Joins two sets; the lower root wins, so roots are stable.
    pub(super) fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        let (low, high) = (ra.min(rb), ra.max(rb));
        if let Some(slot) = self.parent.get_mut(high) {
            *slot = low;
        }
    }
}

/// The groups of sections where each section has another within `buffer`
/// sections (Chebyshev distance). Each group is sorted, and the groups are
/// ordered by their lowest section. The cost is `n` times `(2 * buffer + 1)^2`
/// lookups of `log n`.
// complexity: 21, from before the limit (#1446)
pub(super) fn components(active: &BTreeSet<Section>, buffer: u32) -> Vec<Vec<Section>> {
    let all: Vec<Section> = active.iter().copied().collect();
    let reach = i32::try_from(buffer).unwrap_or(i32::MAX);
    let mut sets = Sets::new(all.len());
    for (i, s) in all.iter().enumerate() {
        // Only the neighbours after `s` in the order: the others find `s` themselves.
        for dx in 0..=reach {
            for dz in -reach..=reach {
                if dx == 0 && dz <= 0 {
                    continue;
                }
                let near = Section {
                    x: s.x.saturating_add(dx),
                    z: s.z.saturating_add(dz),
                };
                if let Ok(j) = all.binary_search(&near) {
                    sets.union(i, j);
                }
            }
        }
    }
    let mut at: Vec<Option<usize>> = vec![None; all.len()];
    let mut out: Vec<Vec<Section>> = Vec::new();
    for (i, s) in all.iter().enumerate() {
        let root = sets.find(i);
        let slot = at.get(root).copied().flatten().unwrap_or_else(|| {
            out.push(Vec::new());
            let n = out.len() - 1;
            if let Some(a) = at.get_mut(root) {
                *a = Some(n);
            }
            n
        });
        if let Some(group) = out.get_mut(slot) {
            group.push(*s);
        }
    }
    out
}
