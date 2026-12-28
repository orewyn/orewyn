//! The Pipeline rule: transforms in turn, by band, rank and plugin ID.

use crate::kernel::events::decision::{Entry, Outcome, Precedence, Ranked, sorted};

/// One transform; the kernel gives it its own meaning through the closure of [`pipeline`].
#[derive(Debug, Clone, PartialEq)]
pub struct Step<T>(pub T);

impl<T> Precedence for Step<T> {
    fn precedence(&self) -> u8 {
        5
    }
}

/// Runs every transform on the output of the one before.
pub fn pipeline<V, T>(
    input: V,
    entries: Vec<Entry<Step<T>>>,
    apply: impl Fn(V, &T) -> V,
) -> (V, Vec<Ranked<Step<T>>>) {
    let mut value = input;
    let mut ranked = Vec::new();
    for e in sorted(entries) {
        value = apply(value, &e.op.0);
        ranked.push(Ranked {
            origin: e.origin,
            op: e.op,
            outcome: Outcome::Combined,
        });
    }
    (value, ranked)
}
