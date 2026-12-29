//! Tests of one stored item component.

use std::collections::BTreeSet;

use orewyn_model::wire::Nbt;
use serde_json::Value;

use crate::vanilla::progress::Id;

/// What a component's stored value has to be.
#[derive(Debug)]
pub enum ComponentTest {
    /// Exactly this value.
    Equals(Value),
    /// Enchantments by name, one of them within the levels.
    Enchanted {
        /// The enchantments; `None` for any.
        ids: Option<BTreeSet<Id>>,
        /// The least level, inclusive.
        min: Option<f64>,
        /// The greatest level, inclusive.
        max: Option<f64>,
    },
}

impl ComponentTest {
    pub(super) fn holds(&self, value: &Nbt) -> bool {
        match self {
            Self::Equals(want) => equals(value, want),
            Self::Enchanted { ids, min, max } => value.as_compound().is_some_and(|levels| {
                levels.iter().any(|(name, level)| {
                    ids.as_ref().is_none_or(|ids| is_one_of(ids, name))
                        && number(level).is_some_and(|level| {
                            min.is_none_or(|m| level >= m) && max.is_none_or(|m| level <= m)
                        })
                })
            }),
        }
    }
}

fn is_one_of(ids: &BTreeSet<Id>, name: &str) -> bool {
    Id::parse(name).is_ok_and(|id| ids.contains(&id))
}

fn number(value: &Nbt) -> Option<f64> {
    Some(match value {
        Nbt::Byte(n) => f64::from(*n),
        Nbt::Short(n) => f64::from(*n),
        Nbt::Int(n) => f64::from(*n),
        Nbt::Float(n) => f64::from(*n),
        Nbt::Double(n) => *n,
        // A level or a damage is far below the numbers that a double rounds.
        Nbt::Long(n) => f64::from(i32::try_from(*n).ok()?),
        _ => return None,
    })
}

/// Whether the stored value is what the JSON of a predicate writes. JSON has one kind of
/// number and keeps a flag apart, NBT does not. The order of a compound does not count.
fn equals(stored: &Nbt, want: &Value) -> bool {
    match (stored, want) {
        (Nbt::String(a), Value::String(b)) => a == b,
        (Nbt::Compound(a), Value::Object(b)) => {
            a.len() == b.len()
                && b.iter()
                    .all(|(key, b)| a.get(key).is_some_and(|a| equals(a, b)))
        }
        (Nbt::List(a), Value::Array(b)) => {
            a.items().len() == b.len() && a.items().iter().zip(b).all(|(a, b)| equals(a, b))
        }
        (a, Value::Bool(b)) => number(a) == Some(f64::from(u8::from(*b))),
        (a, Value::Number(b)) => number(a).is_some_and(|a| Some(a) == b.as_f64()),
        _ => false,
    }
}
