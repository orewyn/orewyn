//! A Value field: Override, then Set, then the modifiers.

use orewyn_contracts::{FieldDef, FieldType};

use super::{Decided, Field, Record, describe};
use crate::kernel::events::decision::{Entry, Outcome, Ranked};
use crate::kernel::events::merge::{Modifiers, ValueOp, to_f64, to_int, value as merge_value};
use crate::kernel::events::wire::{Datum, Modifier, Op};

fn op(d: &Decided) -> Option<ValueOp<Datum>> {
    Some(match &d.decision.op {
        Op::Override(v) => ValueOp::Override(v.clone()),
        Op::Set(v) => ValueOp::Set(v.clone()),
        Op::Modify(Modifier::Plus(x)) if x.is_finite() => ValueOp::Add(*x),
        Op::Modify(Modifier::Times(x)) if x.is_finite() => ValueOp::Mul(*x),
        Op::Modify(Modifier::Clamp(a, b)) if a.is_finite() && b.is_finite() => {
            ValueOp::Clamp(*a, *b)
        }
        _ => return None,
    })
}

fn unop(o: &ValueOp<Datum>) -> Op {
    match o {
        ValueOp::Override(v) => Op::Override(v.clone()),
        ValueOp::Set(v) => Op::Set(v.clone()),
        ValueOp::Add(x) => Op::Modify(Modifier::Plus(*x)),
        ValueOp::Mul(x) => Op::Modify(Modifier::Times(*x)),
        ValueOp::Clamp(a, b) => Op::Modify(Modifier::Clamp(*a, *b)),
    }
}

/// The record of a ranked decision.
pub(super) fn record(f: &FieldDef, r: &Ranked<ValueOp<Datum>>) -> Record {
    let o = unop(&r.op);
    Record {
        origin: r.origin.clone(),
        field: f.name.clone(),
        kind: o.kind(),
        value: describe(&o),
        outcome: r.outcome.clone(),
    }
}

pub(super) fn value(f: &FieldDef, live: &[(usize, &Decided)], default: Option<&Datum>) -> Field {
    let numeric = f.ty == FieldType::Int;
    let entries: Vec<Entry<ValueOp<Datum>>> = live
        .iter()
        .filter_map(|(_, d)| {
            op(d).map(|o| Entry {
                origin: d.origin.clone(),
                op: o,
            })
        })
        .collect();
    let zero = Datum::Int(0);
    let base = default.unwrap_or(&zero).clone();
    let r = merge_value(base, entries, numeric);
    let mut note = None;
    if r.ranked.iter().any(|x| {
        matches!(
            x.outcome,
            Outcome::Lost(crate::kernel::events::decision::Why::EmptyClamp)
        )
    }) {
        note = Some(format!(
            "{}: the clamps have no common range; the first clamp in order is used",
            f.name
        ));
    }
    let has_value = r.ranked.iter().any(|x| {
        matches!(x.op, ValueOp::Override(_) | ValueOp::Set(_)) && matches!(x.outcome, Outcome::Won)
    });
    let untouched = !has_value && r.modifiers == Modifiers::default() && default.is_none();
    let result = match (&r.base, numeric) {
        (Datum::Int(i), true) => Some(Datum::Int(to_int(
            if r.overridden {
                to_f64(*i)
            } else {
                r.modifiers.apply(to_f64(*i))
            },
            f.min,
            f.max,
        ))),
        (b, false) if has_value => Some(b.clone()),
        _ => None,
    };
    Field {
        values: if untouched {
            Vec::new()
        } else {
            result.into_iter().collect()
        },
        ranked: r.ranked.iter().map(|x| record(f, x)).collect(),
        cancelled: false,
        note,
    }
}
