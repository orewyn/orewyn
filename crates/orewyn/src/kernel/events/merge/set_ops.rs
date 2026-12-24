//! The Set operations rule: adds and removes; remove wins.

use crate::kernel::events::decision::{Entry, Outcome, Precedence, Ranked, Why, sorted};

/// A decision on a collection field.
#[derive(Debug, Clone, PartialEq)]
pub enum SetOp<T> {
    /// Adds an element after the default elements.
    Add(T),
    /// Takes an element out, whatever its band.
    Remove(T),
}

impl<T> Precedence for SetOp<T> {
    fn precedence(&self) -> u8 {
        match self {
            Self::Add(_) => 4,
            Self::Remove(_) => 5,
        }
    }
}

/// The result of a collection field.
#[derive(Debug, Clone, PartialEq)]
pub struct SetResult<T> {
    /// The elements: the defaults in order, then the adds in sort order.
    pub items: Vec<T>,
    /// The decisions in sort order, with their outcomes.
    pub ranked: Vec<Ranked<SetOp<T>>>,
}

/// Merges the decisions of one collection field. Duplicates collapse to the
/// first; an element that any decision removes is never in the result.
#[must_use]
pub fn set_ops<T: Clone + PartialEq>(
    default: Vec<T>,
    entries: Vec<Entry<SetOp<T>>>,
) -> SetResult<T> {
    let entries = sorted(entries);
    let removed: Vec<&T> = entries
        .iter()
        .filter_map(|e| match &e.op {
            SetOp::Remove(t) => Some(t),
            SetOp::Add(_) => None,
        })
        .collect();
    let mut items: Vec<T> = Vec::new();
    for d in default {
        if !removed.contains(&&d) && !items.contains(&d) {
            items.push(d);
        }
    }
    let mut ranked = Vec::with_capacity(entries.len());
    for e in &entries {
        let outcome = match &e.op {
            SetOp::Remove(_) => Outcome::Won,
            SetOp::Add(t) if removed.contains(&t) => Outcome::Lost(Why::Removed),
            SetOp::Add(t) if items.contains(t) => Outcome::Agreed,
            SetOp::Add(t) => {
                items.push(t.clone());
                Outcome::Combined
            }
        };
        ranked.push(outcome);
    }
    let ranked = entries
        .into_iter()
        .zip(ranked)
        .map(|(e, outcome)| Ranked {
            origin: e.origin,
            op: e.op,
            outcome,
        })
        .collect();
    SetResult { items, ranked }
}
