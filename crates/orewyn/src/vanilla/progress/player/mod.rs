//! One player's advancement state.

mod dispatch;
mod file;
mod grant;
mod update;
mod visibility;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

pub use dispatch::Outcome;
pub use update::{Added, ProgressEntry, Update};

use crate::vanilla::progress::catalogue::{AdvIdx, CritIdx};
use crate::vanilla::progress::{Catalogue, Timestamp, Trigger};

/// A set of small indices.
#[derive(Debug, Clone, Default)]
pub(crate) struct Bits(Vec<u64>);

impl Bits {
    fn new(len: usize) -> Self {
        Self(vec![0; len.div_ceil(64)])
    }

    fn get(&self, i: usize) -> bool {
        self.0.get(i / 64).is_some_and(|w| w & (1 << (i % 64)) != 0)
    }

    /// Sets bit `i`; true when that changed it.
    fn set(&mut self, i: usize, on: bool) -> bool {
        let changed = self.get(i) != on;
        if let Some(word) = self.0.get_mut(i / 64).filter(|_| changed) {
            *word ^= 1 << (i % 64);
        }
        changed
    }
}

/// A player's criteria, what they still listen for, and what the client has to
/// hear. Always used with the [`Catalogue`] it was made from.
#[derive(Debug, Clone)]
pub struct Progress {
    /// A persistent map, so that a copy of the progress for a view is small.
    obtained: imbl::OrdMap<CritIdx, Timestamp>,
    done: Bits,
    /// Criteria that an event may still complete.
    active: Bits,
    /// Active criteria of each trigger: zero makes an event free.
    remaining: Vec<u32>,
    /// Advancements the client has been told about.
    visible: Bits,
    changed: BTreeSet<AdvIdx>,
    stale_roots: BTreeSet<AdvIdx>,
    first: bool,
    /// Saved progress of advancements this catalogue does not have.
    unknown: BTreeMap<String, Value>,
}

impl Progress {
    /// A player with no progress.
    #[must_use]
    pub fn new(catalogue: &Catalogue) -> Self {
        let mut progress = Self {
            obtained: imbl::OrdMap::new(),
            done: Bits::new(catalogue.len()),
            active: Bits::new(catalogue.criteria_len()),
            remaining: vec![0; Trigger::ALL.len()],
            visible: Bits::new(catalogue.len()),
            changed: BTreeSet::new(),
            stale_roots: BTreeSet::new(),
            first: true,
            unknown: BTreeMap::new(),
        };
        for adv in catalogue.indices() {
            progress.listen(catalogue, adv);
        }
        progress
    }

    /// Whether the advancement is complete.
    #[must_use]
    pub fn is_done(&self, advancement: AdvIdx) -> bool {
        self.done.get(advancement.index())
    }

    /// Whether no criterion was obtained or revoked since `held` was copied from this.
    #[must_use]
    #[cfg(feature = "instance")]
    pub(crate) fn unchanged_since(&self, held: &Self) -> bool {
        self.obtained.ptr_eq(&held.obtained)
    }

    /// When a criterion was obtained.
    #[must_use]
    pub fn obtained(&self, criterion: CritIdx) -> Option<Timestamp> {
        self.obtained.get(&criterion).copied()
    }

    /// How many criteria still listen for `trigger`. The kernel can skip building
    /// an event when this is zero.
    #[must_use]
    pub fn listening(&self, trigger: Trigger) -> u32 {
        self.remaining.get(trigger as usize).copied().unwrap_or(0)
    }

    /// Brings `active` in line with what the advancement still needs.
    fn listen(&mut self, catalogue: &Catalogue, advancement: AdvIdx) {
        let Some(a) = catalogue.advancement(advancement) else {
            return;
        };
        let done = self.is_done(advancement);
        for c in a.criteria() {
            let on = !done && !self.obtained.contains_key(&c);
            if !self.active.set(c.index(), on) {
                continue;
            }
            let Some(criterion) = catalogue.criterion(c) else {
                continue;
            };
            if let Some(n) = self.remaining.get_mut(criterion.trigger as usize) {
                *n = if on {
                    n.saturating_add(1)
                } else {
                    n.saturating_sub(1)
                };
            }
        }
    }
}
