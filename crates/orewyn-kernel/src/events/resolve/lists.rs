//! Veto, Set operations and Pipeline fields.

use crate::model::{Span, Text};
use orewyn_contracts::FieldDef;

use super::{Decided, Field, Record, describe};
use crate::kernel::events::decision::{Entry, Outcome, Ranked};
use crate::kernel::events::merge::{
    SetOp, Step as Tf, VetoOp, pipeline, set_ops, veto as merge_veto,
};
use crate::kernel::events::wire::{Datum, Op, Step};

/// Most lines of the server list sample.
const MAX_SAMPLE: usize = 24;

fn rec(f: &FieldDef, r: &Ranked<impl Sized>, op: &Op) -> Record {
    Record {
        origin: r.origin.clone(),
        field: f.name.clone(),
        kind: op.kind(),
        value: describe(op),
        outcome: r.outcome.clone(),
    }
}

pub(super) fn veto(f: &FieldDef, live: &[(usize, &Decided)]) -> Field {
    let entries = live
        .iter()
        .filter_map(|(_, d)| {
            match d.decision.op {
                Op::Allow => Some(VetoOp::Allow),
                Op::Cancel => Some(VetoOp::Cancel),
                _ => None,
            }
            .map(|op| Entry {
                origin: d.origin.clone(),
                op,
            })
        })
        .collect();
    let r = merge_veto(entries);
    Field {
        values: if r.cancelled {
            vec![Datum::Flag]
        } else {
            Vec::new()
        },
        ranked: r
            .ranked
            .iter()
            .map(|x| {
                let op = match x.op {
                    VetoOp::Allow => Op::Allow,
                    VetoOp::Cancel => Op::Cancel,
                };
                rec(f, x, &op)
            })
            .collect(),
        cancelled: r.cancelled,
        note: None,
    }
}

pub(super) fn set_ops_field(
    f: &FieldDef,
    live: &[(usize, &Decided)],
    default: Option<&Vec<Datum>>,
) -> Field {
    let entries = live
        .iter()
        .filter_map(|(_, d)| {
            match &d.decision.op {
                Op::Add(v) => Some(SetOp::Add(v.clone())),
                Op::Remove(v) => Some(SetOp::Remove(v.clone())),
                _ => None,
            }
            .map(|op| Entry {
                origin: d.origin.clone(),
                op,
            })
        })
        .collect();
    let r = set_ops(default.cloned().unwrap_or_default(), entries);
    let mut items = r.items;
    items.truncate(MAX_SAMPLE);
    Field {
        values: items,
        ranked: r
            .ranked
            .iter()
            .map(|x| {
                let op = match &x.op {
                    SetOp::Add(v) => Op::Add(v.clone()),
                    SetOp::Remove(v) => Op::Remove(v.clone()),
                };
                rec(f, x, &op)
            })
            .collect(),
        cancelled: false,
        note: None,
    }
}

fn apply(input: Text, step: &Step) -> Text {
    match step {
        Step::Prefix(t) => Text {
            spans: t.spans.iter().chain(&input.spans).cloned().collect(),
        },
        Step::Suffix(t) => Text {
            spans: input.spans.iter().chain(&t.spans).cloned().collect(),
        },
        Step::Color(c) => Text {
            spans: input
                .spans
                .into_iter()
                .map(|s| Span {
                    color: Some(c.clone()),
                    ..s
                })
                .collect(),
        },
        Step::Replace(t) => t.clone(),
    }
}

pub(super) fn pipeline_field(
    f: &FieldDef,
    live: &[(usize, &Decided)],
    default: Option<&Datum>,
) -> Field {
    let entries = live
        .iter()
        .filter_map(|(_, d)| match &d.decision.op {
            Op::Transform(s) => Some(Entry {
                origin: d.origin.clone(),
                op: Tf(s.clone()),
            }),
            _ => None,
        })
        .collect();
    let input = match default {
        Some(Datum::Text(t)) => t.clone(),
        _ => Text::default(),
    };
    let (out, ranked) = pipeline(input, entries, |t, s: &Step| apply(t, s));
    Field {
        values: vec![Datum::Text(out)],
        ranked: ranked
            .iter()
            .map(|x| rec(f, x, &Op::Transform(x.op.0.clone())))
            .collect(),
        cancelled: false,
        note: None,
    }
}

#[allow(
    dead_code,
    reason = "keeps the Outcome import used by the doc of this module"
)]
const _: Option<Outcome> = None;
