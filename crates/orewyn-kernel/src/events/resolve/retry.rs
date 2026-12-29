//! What an apply check that failed takes away before the next merge.

use std::collections::BTreeMap;

use orewyn_contracts::EventDef;

use super::{Decided, Resolution};

/// Adds to `dropped` the decisions that won on the fields that name `check`, so that the next
/// [`resolve`](super::resolve) leaves them out. `None` when no decision won on them; else
/// whether one of those fields still has a decision.
#[must_use]
pub(crate) fn drop_winners(
    def: &EventDef,
    check: &str,
    decided: &[Decided],
    resolution: &Resolution,
    dropped: &mut BTreeMap<usize, String>,
) -> Option<bool> {
    let mut any = false;
    let mut left = false;
    for f in def
        .fields
        .iter()
        .filter(|f| f.check.as_deref() == Some(check))
    {
        for &i in resolution.winners.get(&f.name).into_iter().flatten() {
            dropped.insert(i, check.to_owned());
            any = true;
        }
        left |= decided
            .iter()
            .enumerate()
            .any(|(i, d)| d.decision.field == f.name && !dropped.contains_key(&i));
    }
    any.then_some(left)
}
