//! Resolve: the host merges the decisions of one event, field by field.

mod describe;
mod lists;
#[cfg(test)]
mod model;
mod retry;
mod value;

use std::borrow::Cow;
use std::collections::{BTreeMap, VecDeque};

use orewyn_contracts::{DecisionKind, EventDef, FieldDef, MergeRule};

use super::decision::{Origin, Outcome};
use super::wire::{Datum, Decision, FieldResult};
pub use describe::describe;
pub(crate) use retry::drop_winners;

/// A decision and who made it.
#[derive(Debug, Clone, PartialEq)]
pub struct Decided {
    /// Who.
    pub origin: Origin,
    /// What.
    pub decision: Decision,
}

/// What a field is before any decision: the default of the edge or of the event.
#[derive(Debug, Clone, Default)]
pub struct Defaults {
    /// The default of a Value or Pipeline field.
    pub one: BTreeMap<Cow<'static, str>, Datum>,
    /// The default collection of a Set operations field.
    pub many: BTreeMap<Cow<'static, str>, Vec<Datum>>,
}

/// What the inspector shows for one decision.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// Who.
    pub origin: Origin,
    /// The field.
    pub field: String,
    /// The kind.
    pub kind: DecisionKind,
    /// The value, as text.
    pub value: String,
    /// What became of it.
    pub outcome: Outcome,
}

/// The result of resolving one event.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Resolution {
    /// Whether any Veto field cancelled the event.
    pub cancelled: bool,
    /// The fields that a decision touched.
    pub fields: Vec<FieldResult>,
    /// Every decision with its outcome, field by field: those dropped at apply in the order
    /// in which they were decided, then the others in sort order.
    pub records: Vec<Record>,
    /// For each field, the indices (into the decisions) that won. An apply
    /// check that fails drops these.
    pub winners: BTreeMap<String, Vec<usize>>,
    /// The inspector notes, such as an empty clamp.
    pub notes: Vec<String>,
}

/// What one field gave: its values and its ranked decisions.
pub(crate) struct Field {
    pub values: Vec<Datum>,
    pub ranked: Vec<Record>,
    pub cancelled: bool,
    pub note: Option<String>,
}

/// Merges the decisions of an event. A decision in `dropped` (by index) is
/// left out and shows as dropped at apply, with the check that failed.
#[must_use]
pub fn resolve(
    def: &EventDef,
    decided: &[Decided],
    dropped: &BTreeMap<usize, String>,
    defaults: &Defaults,
) -> Resolution {
    let mut out = Resolution::default();
    // Nothing touches a field, so there is nothing to merge.
    if decided.is_empty() {
        return out;
    }
    let mut carried: BTreeMap<String, Datum> = BTreeMap::new();
    let order = def
        .stages
        .iter()
        .filter_map(|s| def.field(s))
        .chain(def.fields.iter().filter(|f| !def.stages.contains(&f.name)));
    for f in order {
        let mut live: Vec<(usize, &Decided)> = Vec::new();
        for (i, d) in decided
            .iter()
            .enumerate()
            .filter(|(_, d)| d.decision.field == f.name)
        {
            if let Some(check) = dropped.get(&i) {
                out.records.push(Record {
                    origin: d.origin.clone(),
                    field: f.name.clone(),
                    kind: d.decision.op.kind(),
                    value: describe(&d.decision.op),
                    outcome: Outcome::Dropped(check.clone()),
                });
            } else {
                live.push((i, d));
            }
        }
        if live.is_empty() {
            if let Some(v) = carried.get(&f.name) {
                out.fields.push(FieldResult {
                    field: f.name.clone(),
                    values: vec![v.clone()],
                });
            }
            continue;
        }
        let base = carried
            .get(&f.name)
            .or_else(|| defaults.one.get(f.name.as_str()));
        let r = match f.rule {
            MergeRule::Veto => lists::veto(f, &live),
            MergeRule::Value => value::value(f, &live, base),
            MergeRule::SetOps => lists::set_ops_field(f, &live, defaults.many.get(f.name.as_str())),
            MergeRule::Pipeline => lists::pipeline_field(f, &live, base),
        };
        finish(def, f, &live, r, &mut out, &mut carried);
    }
    out
}

fn finish(
    def: &EventDef,
    f: &FieldDef,
    live: &[(usize, &Decided)],
    r: Field,
    out: &mut Resolution,
    carried: &mut BTreeMap<String, Datum>,
) {
    out.cancelled |= r.cancelled;
    out.notes.extend(r.note);
    // Each ranked record belongs to the first unclaimed decision with the same origin and value.
    let mut unclaimed: BTreeMap<(&Origin, String), VecDeque<usize>> = BTreeMap::new();
    for (i, d) in live {
        unclaimed
            .entry((&d.origin, describe(&d.decision.op)))
            .or_default()
            .push_back(*i);
    }
    let mut winners = Vec::new();
    for rec in &r.ranked {
        let hit = unclaimed
            .get_mut(&(&rec.origin, rec.value.clone()))
            .and_then(VecDeque::pop_front);
        if let (Some(i), true) = (hit, matches!(rec.outcome, Outcome::Won | Outcome::Agreed)) {
            winners.push(i);
        }
    }
    out.records.extend(r.ranked);
    out.winners.insert(f.name.clone(), winners);
    if !r.values.is_empty() {
        let next = def
            .stages
            .iter()
            .position(|s| s == &f.name)
            .and_then(|k| def.stages.get(k + 1));
        if let (Some(n), Some(k)) = (next, r.values.first()) {
            carried.insert(n.clone(), k.clone());
        }
        out.fields.push(FieldResult {
            field: f.name.clone(),
            values: r.values,
        });
    }
}
