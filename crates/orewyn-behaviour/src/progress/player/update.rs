//! The changes a client has to hear about, as neutral data.

use super::{Progress, visibility};
use crate::vanilla::progress::catalogue::{AdvIdx, CritIdx};
use crate::vanilla::progress::{Catalogue, Timestamp};

/// An advancement the client has not heard of. Its definition is in the
/// [`Catalogue`], including its position.
pub type Added = AdvIdx;

/// The progress of one visible advancement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressEntry {
    /// The advancement.
    pub advancement: AdvIdx,
    /// Every criterion, with when it was obtained.
    pub criteria: Vec<(CritIdx, Option<Timestamp>)>,
}

/// One change set for a client's advancement screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Update {
    /// Whether the client must forget what it had.
    pub reset: bool,
    /// Advancements that became visible.
    pub added: Vec<Added>,
    /// Advancements that stopped being visible.
    pub removed: Vec<AdvIdx>,
    /// Progress of visible advancements that changed or were added.
    pub progress: Vec<ProgressEntry>,
}

impl Progress {
    /// The changes since the last call; `None` when there are none. The first
    /// call resets the client.
    pub fn take_update(&mut self, catalogue: &Catalogue) -> Option<Update> {
        if !self.first && self.stale_roots.is_empty() && self.changed.is_empty() {
            return None;
        }
        let mut update = Update {
            reset: self.first,
            ..Update::default()
        };
        for root in std::mem::take(&mut self.stale_roots) {
            self.refresh_tree(catalogue, root, &mut update);
        }
        for adv in std::mem::take(&mut self.changed) {
            if let Some(a) = catalogue
                .advancement(adv)
                .filter(|_| self.visible.get(adv.index()))
            {
                update.progress.push(ProgressEntry {
                    advancement: adv,
                    criteria: a.criteria().map(|c| (c, self.obtained(c))).collect(),
                });
            }
        }
        self.first = false;
        let empty = update.added.is_empty() && update.removed.is_empty();
        (update.reset || !empty || !update.progress.is_empty()).then_some(update)
    }

    fn refresh_tree(&mut self, catalogue: &Catalogue, root: AdvIdx, update: &mut Update) {
        // A tree without any display, such as the recipes, is never visible.
        if !catalogue.tree_is_shown(root) {
            return;
        }
        let mut now = Vec::new();
        self.evaluate(catalogue, root, &mut visibility::start(), &mut |a, v| {
            now.push((a, v));
        });
        for (adv, visible) in now {
            if !self.visible.set(adv.index(), visible) {
                continue;
            }
            if visible {
                update.added.push(adv);
                self.changed.insert(adv);
            } else {
                update.removed.push(adv);
            }
        }
        // Identifier order, so that the result does not depend on the walk.
        update.added.sort_unstable();
        update.removed.sort_unstable();
    }
}
