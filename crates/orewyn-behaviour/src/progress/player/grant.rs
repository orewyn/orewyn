//! Granting and revoking, as the `advancement` command and triggers do.

use super::Progress;
use crate::vanilla::progress::catalogue::{AdvIdx, Advancement, CritIdx};
use crate::vanilla::progress::{Catalogue, Timestamp};

impl Progress {
    /// Grants one criterion. True when it was not already obtained. Completion
    /// and its rewards are reported by [`Progress::is_done`] turning true.
    pub fn grant(&mut self, catalogue: &Catalogue, criterion: CritIdx, at: Timestamp) -> bool {
        let Some(c) = catalogue.criterion(criterion) else {
            return false;
        };
        if self.obtained.contains_key(&criterion) {
            return false;
        }
        self.obtained.insert(criterion, at);
        self.settle(catalogue, c.advancement);
        true
    }

    /// Revokes one criterion. True when it was obtained.
    pub fn revoke(&mut self, catalogue: &Catalogue, criterion: CritIdx) -> bool {
        let Some(c) = catalogue.criterion(criterion) else {
            return false;
        };
        if self.obtained.remove(&criterion).is_none() {
            return false;
        }
        self.settle(catalogue, c.advancement);
        true
    }

    /// Grants every missing criterion. True when the advancement became done.
    pub fn grant_all(&mut self, catalogue: &Catalogue, adv: AdvIdx, at: Timestamp) -> bool {
        let was = self.is_done(adv);
        for c in catalogue
            .advancement(adv)
            .into_iter()
            .flat_map(Advancement::criteria)
        {
            self.grant(catalogue, c, at);
        }
        !was && self.is_done(adv)
    }

    /// Revokes every criterion of the advancement. True when any was obtained.
    pub fn revoke_all(&mut self, catalogue: &Catalogue, adv: AdvIdx) -> bool {
        let mut any = false;
        for c in catalogue
            .advancement(adv)
            .into_iter()
            .flat_map(Advancement::criteria)
        {
            any |= self.revoke(catalogue, c);
        }
        any
    }

    /// Recomputes `done` after a criterion changed.
    fn settle(&mut self, catalogue: &Catalogue, adv: AdvIdx) {
        self.changed.insert(adv);
        if self.recompute(catalogue, adv)
            && let Some(a) = catalogue.advancement(adv)
        {
            self.stale_roots.insert(a.root);
        }
        self.listen(catalogue, adv);
    }

    /// True when `done` changed.
    pub(super) fn recompute(&mut self, catalogue: &Catalogue, adv: AdvIdx) -> bool {
        let done = catalogue.advancement(adv).is_some_and(|a| {
            !a.requirements.is_empty()
                && a.requirements
                    .iter()
                    .all(|group| group.iter().any(|c| self.obtained.contains_key(c)))
        });
        self.done.set(adv.index(), done)
    }
}
