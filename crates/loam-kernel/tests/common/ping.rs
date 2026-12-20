//! Status decisions of 0.0.2 as decision lists.

use loam_kernel::TickInput;
use loam_kernel::events::wire::{BatchDecisions, Body, Datum, Decision, Op};
use loam_model::StatusDecision;

/// The decisions that set the fields of `d`, for each status ping in the
/// batches of this call: what a 0.0.2 plugin returned for a ping.
pub fn decided(input: &TickInput, f: impl Fn(usize) -> StatusDecision) -> Vec<BatchDecisions> {
    input
        .decide
        .iter()
        .map(|b| BatchDecisions {
            event: b.event.clone(),
            items: b
                .items
                .iter()
                .enumerate()
                .map(|(i, item)| match item.body {
                    Body::Ping(_) => as_decisions(&f(i)),
                    _ => Vec::new(),
                })
                .collect(),
        })
        .collect()
}

fn as_decisions(d: &StatusDecision) -> Vec<Decision> {
    let set = |field: &str, v: Datum| Decision {
        field: field.to_owned(),
        op: Op::Set(v),
    };
    let mut out = Vec::new();
    if let Some(v) = &d.motd {
        out.push(set("motd", Datum::Text(v.clone())));
    }
    if let Some(v) = &d.version_name {
        out.push(set("version-name", Datum::Str(v.clone())));
    }
    if let Some(v) = d.protocol {
        out.push(set("protocol", Datum::Int(i64::from(v))));
    }
    if let Some(v) = d.online {
        out.push(set("online", Datum::Int(i64::from(v))));
    }
    if let Some(v) = d.max {
        out.push(set("max", Datum::Int(i64::from(v))));
    }
    for e in d.sample.iter().flatten() {
        out.push(Decision {
            field: "sample".to_owned(),
            op: Op::Add(Datum::Entry(e.clone())),
        });
    }
    if let Some(v) = &d.favicon {
        out.push(set("favicon", Datum::Bytes(v.clone())));
    }
    out
}
