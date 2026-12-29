//! The decisions of a plugin, as the host reads them.

use super::Decision;
use super::convert::spans;
use super::decisions::{Modifier, Op, Step, Value};
use crate::world::orewyn::plugin::types as t;
use crate::world::orewyn::status::ping as p;
use alloc::string::ToString;

fn value_out(v: Value) -> t::Value {
    match v {
        Value::Text(s) => t::Value::Text(spans(s)),
        Value::Str(s) => t::Value::Str(s),
        Value::Int(i) => t::Value::Int(i),
        Value::Bytes(b) => t::Value::Bytes(b),
        Value::Entry(e) => t::Value::Entry(p::SampleEntry {
            name: e.name,
            uuid: e.uuid.to_string(),
        }),
        Value::Player(h) => t::Value::Player(h.to_wit()),
        Value::Flag => t::Value::Flag,
        Value::Strings(s) => t::Value::Strings(s),
    }
}

fn modifier_out(m: Modifier) -> t::Modifier {
    match m {
        Modifier::Plus(x) => t::Modifier::Plus(x),
        Modifier::Times(x) => t::Modifier::Times(x),
        Modifier::Clamp { low, high } => t::Modifier::Clamp(t::ClampRange { low, high }),
    }
}

fn step_out(s: Step) -> t::Step {
    match s {
        Step::Prefix(x) => t::Step::Prefix(spans(x)),
        Step::Suffix(x) => t::Step::Suffix(spans(x)),
        Step::Color(c) => t::Step::Color(c),
        Step::Replace(x) => t::Step::Replace(spans(x)),
    }
}

pub(crate) fn decision_out(d: Decision) -> t::Decision {
    let op = match d.op {
        Op::Allow => t::Op::Allow,
        Op::Cancel => t::Op::Cancel,
        Op::Override(v) => t::Op::Override(value_out(v)),
        Op::Set(v) => t::Op::Set(value_out(v)),
        Op::Modify(m) => t::Op::Modify(modifier_out(m)),
        Op::Add(v) => t::Op::Add(value_out(v)),
        Op::Remove(v) => t::Op::Remove(value_out(v)),
        Op::Transform(s) => t::Op::Transform(step_out(s)),
    };
    t::Decision {
        field: d.field.into(),
        op,
    }
}
