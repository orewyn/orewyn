//! The criteria of each trigger, filed by the subject they require.

use std::collections::BTreeMap;

use super::{CritIdx, Criterion};
use crate::vanilla::progress::{Id, Trigger};

#[derive(Debug, Default)]
pub(crate) struct Bucket {
    all: Vec<CritIdx>,
    any: Vec<CritIdx>,
    by_subject: BTreeMap<Id, Vec<CritIdx>>,
}

/// The criteria to check for one event: two slices, never a copy.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Candidates<'a>(&'a [CritIdx], &'a [CritIdx]);

impl<'a> Candidates<'a> {
    pub(crate) fn iter(self) -> impl Iterator<Item = CritIdx> + use<'a> {
        self.0.iter().chain(self.1).copied()
    }
}

impl Bucket {
    /// Without a subject every criterion is checked, so that the event's missing
    /// fact is reported rather than guessed.
    pub(crate) fn candidates(&self, subject: Option<&Id>) -> Candidates<'_> {
        match subject {
            Some(id) => {
                let filed = self.by_subject.get(id).map_or(&[][..], Vec::as_slice);
                Candidates(filed, &self.any)
            }
            None => Candidates(&self.all, &[]),
        }
    }
}

/// One bucket for each trigger, in the order of [`Trigger::ALL`].
pub(crate) fn build(criteria: &[Criterion]) -> Vec<Bucket> {
    let mut buckets: Vec<Bucket> = Trigger::ALL.iter().map(|_| Bucket::default()).collect();
    for (i, c) in (0..).zip(criteria) {
        let i = CritIdx(i);
        let Some(bucket) = buckets.get_mut(c.trigger as usize) else {
            continue;
        };
        // `impossible` is only ever granted by a command.
        if c.trigger == Trigger::Impossible {
            continue;
        }
        bucket.all.push(i);
        let path = c.trigger.spec().subject;
        let ids = (!path.is_empty())
            .then(|| c.conditions.required_ids(path))
            .flatten();
        match ids {
            Some(ids) => {
                for id in ids {
                    bucket.by_subject.entry(id).or_default().push(i);
                }
            }
            None => bucket.any.push(i),
        }
    }
    buckets
}
