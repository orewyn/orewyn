//! The Value rule: Override, then Set, then the modifiers.

use crate::kernel::events::decision::{Entry, Outcome, Precedence, Ranked, Why, sorted, why_lower};

/// A decision on a Value field.
#[derive(Debug, Clone, PartialEq)]
pub enum ValueOp<V> {
    /// The final value. Modifiers do not apply.
    Override(V),
    /// The base value. Modifiers still apply.
    Set(V),
    /// Added to the base.
    Add(f64),
    /// Multiplies the sum.
    Mul(f64),
    /// Limits the result to a range, both ends included.
    Clamp(f64, f64),
}

impl<V> Precedence for ValueOp<V> {
    fn precedence(&self) -> u8 {
        match self {
            Self::Override(_) => 3,
            Self::Set(_) => 4,
            Self::Add(_) | Self::Mul(_) | Self::Clamp(..) => 5,
        }
    }
}

/// The modifiers of a field, each in sort order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Modifiers {
    /// Summands.
    pub adds: Vec<f64>,
    /// Factors.
    pub muls: Vec<f64>,
    /// The intersection of all clamps.
    pub clamp: Option<(f64, f64)>,
}

impl Modifiers {
    /// `clamp((base + sum of adds) * product of muls)`. The sums and products
    /// run in sort order, because floating point arithmetic is not associative.
    #[must_use]
    pub fn apply(&self, base: f64) -> f64 {
        let sum = self.adds.iter().fold(base, |acc, a| acc + a);
        let product = self.muls.iter().fold(sum, |acc, m| acc * m);
        match self.clamp {
            Some((lo, hi)) => product.max(lo).min(hi),
            None => product,
        }
    }
}

/// The result of a Value field before the modifiers become a number.
#[derive(Debug, Clone, PartialEq)]
pub struct ValueResult<V> {
    /// The winning Override or Set, or the default.
    pub base: V,
    /// Whether the base is an Override: the modifiers then do not apply.
    pub overridden: bool,
    /// The modifiers that apply.
    pub modifiers: Modifiers,
    /// The decisions in sort order, with their outcomes.
    pub ranked: Vec<Ranked<ValueOp<V>>>,
}

fn same_kind<V>(a: &ValueOp<V>, b: &ValueOp<V>) -> bool {
    a.precedence() == b.precedence()
}

/// Merges the decisions of one Value field. `numeric` says whether
/// modifiers mean anything.
#[must_use]
pub fn value<V: Clone + PartialEq>(
    default: V,
    entries: Vec<Entry<ValueOp<V>>>,
    numeric: bool,
) -> ValueResult<V> {
    let entries = sorted(entries);
    let winner = entries
        .iter()
        .find(|e| matches!(e.op, ValueOp::Override(_) | ValueOp::Set(_)))
        .cloned();
    let overridden = winner
        .as_ref()
        .is_some_and(|w| matches!(w.op, ValueOp::Override(_)));
    let base = match winner.as_ref().map(|w| &w.op) {
        Some(ValueOp::Override(v) | ValueOp::Set(v)) => v.clone(),
        _ => default,
    };
    let mut modifiers = Modifiers::default();
    let mut first_clamp: Option<(f64, f64)> = None;
    let mut clamp_empty = false;
    let mut ranked = Vec::with_capacity(entries.len());
    for e in entries {
        let outcome = match (&e.op, &winner) {
            (ValueOp::Override(v) | ValueOp::Set(v), Some(w)) => {
                scalar_outcome(&e, w, &base, v, overridden)
            }
            (ValueOp::Override(_) | ValueOp::Set(_), None) => Outcome::Won,
            (_, _) if !numeric => Outcome::Lost(Why::NotNumeric),
            (_, _) if overridden => Outcome::Lost(Why::LowerKind),
            (ValueOp::Add(a), _) => {
                modifiers.adds.push(*a);
                Outcome::Combined
            }
            (ValueOp::Mul(m), _) => {
                modifiers.muls.push(*m);
                Outcome::Combined
            }
            (ValueOp::Clamp(lo, hi), _) => {
                let (lo, hi) = (lo.min(*hi), lo.max(*hi));
                if clamp_empty {
                    Outcome::Lost(Why::EmptyClamp)
                } else if let Some((flo, fhi)) = first_clamp {
                    let (nlo, nhi) = (flo.max(lo), fhi.min(hi));
                    if nlo <= nhi {
                        modifiers.clamp = Some((nlo, nhi));
                        first_clamp = Some((nlo, nhi));
                        Outcome::Combined
                    } else {
                        // No common range: the first clamp in sort order stands alone.
                        clamp_empty = true;
                        modifiers.clamp = modifiers_first(&ranked);
                        Outcome::Lost(Why::EmptyClamp)
                    }
                } else {
                    first_clamp = Some((lo, hi));
                    modifiers.clamp = Some((lo, hi));
                    Outcome::Combined
                }
            }
        };
        ranked.push(Ranked {
            origin: e.origin,
            op: e.op,
            outcome,
        });
    }
    ValueResult {
        base,
        overridden,
        modifiers,
        ranked,
    }
}

/// The range of the first clamp among the ranked decisions.
fn modifiers_first<V>(ranked: &[Ranked<ValueOp<V>>]) -> Option<(f64, f64)> {
    ranked.iter().find_map(|r| match r.op {
        ValueOp::Clamp(lo, hi) => Some((lo.min(hi), lo.max(hi))),
        _ => None,
    })
}

fn scalar_outcome<V: PartialEq>(
    e: &Entry<ValueOp<V>>,
    w: &Entry<ValueOp<V>>,
    base: &V,
    v: &V,
    overridden: bool,
) -> Outcome {
    if e.origin == w.origin && same_kind(&e.op, &w.op) && v == base {
        return Outcome::Won;
    }
    if !same_kind(&e.op, &w.op) {
        // A Set with an Override above it, or an Override below nothing.
        return Outcome::Lost(Why::LowerKind);
    }
    if v == base {
        return Outcome::Agreed;
    }
    let _ = overridden;
    Outcome::Lost(why_lower(&w.origin, &e.origin))
}
