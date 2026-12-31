//! Status decisions of 0.0.2 as decision lists.

use orewyn_kernel::events::wire::{BatchDecisions, Body, Datum, Decision, Item, Op};
use orewyn_kernel::{PluginSlot, TickInput, TickOutput};
use orewyn_model::model::StatusDecision;

use super::{manifest, plugin};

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
            unread: Vec::new(),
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

/// A decision list for each item of the batch of `event`, from `f`.
pub fn decide_event(
    input: &TickInput,
    event: &str,
    f: impl Fn(&Item) -> Vec<Decision>,
) -> Vec<BatchDecisions> {
    input
        .decide
        .iter()
        .filter(|b| b.event == event)
        .map(|b| BatchDecisions {
            event: b.event.clone(),
            items: b.items.iter().map(&f).collect(),
            unread: Vec::new(),
        })
        .collect()
}

pub fn set(field: &str, v: Datum) -> Decision {
    Decision {
        field: field.to_owned(),
        op: Op::Set(v),
    }
}

pub fn over(field: &str, v: Datum) -> Decision {
    Decision {
        field: field.to_owned(),
        op: Op::Override(v),
    }
}

pub fn op(field: &str, op: Op) -> Decision {
    Decision {
        field: field.to_owned(),
        op,
    }
}

pub fn text(s: &str) -> Datum {
    Datum::Text(orewyn_model::model::Text::plain(s))
}

/// Decisions of a ping handler, for every ping in the tick.
pub fn on_ping(input: &TickInput, list: impl Fn() -> Vec<Decision>) -> Vec<BatchDecisions> {
    decide_event(input, "orewyn:status/ping", |_| list())
}

/// The output of a call that decides `decided` and does nothing else.
pub fn decides(decided: Vec<BatchDecisions>) -> TickOutput {
    TickOutput {
        decided,
        ..TickOutput::default()
    }
}

/// A plugin that answers every ping with the decisions of `list`.
pub fn pinger(
    id: &str,
    body: &str,
    list: impl Fn() -> Vec<Decision> + Send + 'static,
) -> PluginSlot {
    plugin(manifest(id, body), move |input| {
        Ok(decides(on_ping(input, &list)))
    })
    .0
}
