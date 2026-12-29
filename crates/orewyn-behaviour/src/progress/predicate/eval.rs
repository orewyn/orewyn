use super::{External, Pred, Verdict};
use crate::vanilla::progress::{Fact, TriggerEvent};

impl Pred {
    /// Checks the condition against `fact`, which is part of `event`.
    #[must_use]
    pub fn test(&self, fact: &Fact, event: &TriggerEvent, external: &dyn External) -> Verdict {
        let sub = |p: &Pred, f: &Fact| p.test(f, event, external);
        match self {
            Self::All(parts) => all(parts.iter().map(|p| sub(p, fact))),
            Self::Any(parts) => !all(parts.iter().map(|p| !sub(p, fact))),
            Self::Not(part) => !sub(part, fact),
            Self::Field(key, part) | Self::Key(key, part) => match fact {
                Fact::Record(map) => match map.get(key.as_ref()) {
                    Some(value) => sub(part, value),
                    None if matches!(self, Self::Key(..)) => Verdict::False,
                    None => Verdict::Unknown,
                },
                Fact::Absent => Verdict::False,
                _ => Verdict::Unknown,
            },
            Self::Is(_)
            | Self::Holds(_)
            | Self::Text(_)
            | Self::Bool(_)
            | Self::Component(_)
            | Self::Range { .. } => leaf(fact, |f| self.value(f)),
            Self::Each { parts, distinct } => leaf_verdict(fact, |f| match f {
                Fact::List(list) => each(parts, list, *distinct, event, external),
                _ => Verdict::Unknown,
            }),
            Self::Inventory(parts) => inventory(parts, fact, event, external),
            Self::Unsupported { part, raw } => external.test(part, raw, event),
        }
    }

    /// What a condition on one value says of `fact`; `None` when the fact is of another
    /// kind.
    fn value(&self, fact: &Fact) -> Option<bool> {
        Some(match (self, fact) {
            (Self::Is(set), Fact::Id(id)) => set.contains(id),
            (Self::Holds(set), Fact::List(l)) => l
                .iter()
                .any(|f| matches!(f, Fact::Id(i) if set.contains(i))),
            (Self::Text(want), Fact::Text(text)) => text == want.as_ref(),
            (Self::Bool(want), Fact::Bool(b)) => b == want,
            (Self::Component(test), Fact::Nbt(value)) => test.holds(value),
            (Self::Range { min, max }, Fact::Number(n)) => {
                min.is_none_or(|m| *n >= m) && max.is_none_or(|m| *n <= m)
            }
            _ => return None,
        })
    }
}

fn leaf(fact: &Fact, f: impl FnOnce(&Fact) -> Option<bool>) -> Verdict {
    leaf_verdict(fact, |fact| f(fact).map_or(Verdict::Unknown, Verdict::from))
}

fn leaf_verdict(fact: &Fact, f: impl FnOnce(&Fact) -> Verdict) -> Verdict {
    match fact {
        Fact::Absent => Verdict::False,
        _ => f(fact),
    }
}

/// "And" over verdicts, stopping at the first false one.
fn all(verdicts: impl Iterator<Item = Verdict>) -> Verdict {
    let mut result = Verdict::True;
    for v in verdicts {
        result = result.and(v);
        if result == Verdict::False {
            break;
        }
    }
    result
}

/// ponytail: distinct matching is greedy, like vanilla's; a part may take an
/// entry that a later, narrower part needed. Upgrade path: bipartite matching.
fn each(
    parts: &[Pred],
    list: &[Fact],
    distinct: bool,
    event: &TriggerEvent,
    external: &dyn External,
) -> Verdict {
    let mut used = vec![false; if distinct { list.len() } else { 0 }];
    all(parts.iter().map(|part| {
        let mut best = Verdict::False;
        for (i, entry) in list.iter().enumerate() {
            if used.get(i) == Some(&true) {
                continue;
            }
            best = best.or(part.test(entry, event, external));
            if best == Verdict::True {
                if let Some(slot) = used.get_mut(i) {
                    *slot = true;
                }
                break;
            }
        }
        best
    }))
}

fn inventory(
    parts: &[Pred],
    fact: &Fact,
    event: &TriggerEvent,
    external: &dyn External,
) -> Verdict {
    match parts {
        [] => Verdict::True,
        [one] => fact
            .get("changed")
            .map_or(Verdict::Unknown, |f| one.test(f, event, external)),
        _ => match fact.get("items") {
            Some(Fact::List(items)) => each(parts, items, false, event, external),
            _ => Verdict::Unknown,
        },
    }
}
