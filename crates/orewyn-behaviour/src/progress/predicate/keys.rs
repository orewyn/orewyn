use std::collections::BTreeSet;

use super::Pred;
use crate::vanilla::progress::Id;

impl Pred {
    /// Calls `f` with the name of every unsupported part.
    pub fn visit(&self, f: &mut dyn FnMut(&str)) {
        match self {
            Self::All(parts)
            | Self::Any(parts)
            | Self::Inventory(parts)
            | Self::Each { parts, .. } => {
                for p in parts {
                    p.visit(f);
                }
            }
            Self::Not(part) | Self::Field(_, part) | Self::Key(_, part) => part.visit(f),
            Self::Unsupported { part, .. } => f(part),
            _ => {}
        }
    }

    /// The identifiers that the fact at `path` must be one of for the condition to
    /// be anything but false; `None` when it does not restrict that fact.
    #[must_use]
    pub fn required_ids(&self, path: &[&str]) -> Option<BTreeSet<Id>> {
        match self {
            Self::All(parts) => parts
                .iter()
                .filter_map(|p| p.required_ids(path))
                .min_by_key(BTreeSet::len),
            Self::Any(parts) => parts.iter().try_fold(BTreeSet::new(), |mut all, p| {
                all.extend(p.required_ids(path)?);
                Some(all)
            }),
            Self::Field(key, part) | Self::Key(key, part) => match path.split_first() {
                Some((first, rest)) if *first == key.as_ref() => part.required_ids(rest),
                _ => None,
            },
            Self::Is(set) if path.is_empty() => Some(set.clone()),
            // A change of any item that one of the predicates wants can complete
            // the set, so the criterion is filed under all of them.
            Self::Inventory(parts) if path == ["changed", "id"] && !parts.is_empty() => {
                parts.iter().try_fold(BTreeSet::new(), |mut all, p| {
                    all.extend(p.required_ids(&["id"])?);
                    Some(all)
                })
            }
            _ => None,
        }
    }
}
