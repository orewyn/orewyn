//! Builds the facts that satisfy a condition, to show that each vanilla
//! criterion can be earned through the index.

use std::collections::BTreeMap;

use orewyn_behaviour::progress::Fact;
use orewyn_behaviour::progress::predicate::Pred;

fn empty() -> Fact {
    Fact::Record(BTreeMap::new())
}

/// Two facts that both have to hold.
fn merge(a: Fact, b: Fact) -> Fact {
    match (a, b) {
        (Fact::Record(mut a), Fact::Record(b)) => {
            for (key, value) in b {
                let value = match a.remove(&key) {
                    Some(old) => merge(old, value),
                    None => value,
                };
                a.insert(key, value);
            }
            Fact::Record(a)
        }
        (Fact::List(mut a), Fact::List(b)) => {
            a.extend(b);
            Fact::List(a)
        }
        (a, b) if b == empty() => a,
        (_, b) => b,
    }
}

/// Facts for which `pred` is false: every field it looks at is absent.
fn refute(pred: &Pred) -> Fact {
    match pred {
        Pred::All(parts) | Pred::Any(parts) => {
            parts.iter().fold(empty(), |f, p| merge(f, refute(p)))
        }
        Pred::Field(key, _) => Fact::record([(key.to_string(), Fact::Absent)]),
        _ => empty(),
    }
}

/// Facts for which `pred` is true; `None` when it has a part orewyn cannot check.
pub fn satisfy(pred: &Pred) -> Option<Fact> {
    Some(match pred {
        Pred::All(parts) => parts
            .iter()
            .try_fold(empty(), |f, p| Some(merge(f, satisfy(p)?)))?,
        Pred::Any(parts) => parts.iter().find_map(satisfy)?,
        Pred::Not(part) => refute(part),
        Pred::Field(key, part) | Pred::Key(key, part) => {
            Fact::record([(key.to_string(), satisfy(part)?)])
        }
        Pred::Is(set) => Fact::Id(set.first()?.clone()),
        Pred::Holds(set) => Fact::List(vec![Fact::Id(set.first()?.clone())]),
        Pred::Text(text) => Fact::Text(text.to_string().into()),
        Pred::Bool(b) => Fact::Bool(*b),
        Pred::Range { min, max } => Fact::Number(min.or(*max).unwrap_or(0.0)),
        Pred::Each { parts, .. } => Fact::List(parts.iter().map(satisfy).collect::<Option<_>>()?),
        Pred::Inventory(parts) => {
            let items: Vec<Fact> = parts.iter().map(satisfy).collect::<Option<_>>()?;
            let changed = items.first().cloned().unwrap_or_else(empty);
            Fact::record([("changed", changed), ("items", Fact::List(items))])
        }
        Pred::Unsupported { .. } => return None,
    })
}
