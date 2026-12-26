//! Values, decisions and reactions between the SDK's types and the bindings.

use super::Decision;
use super::convert::{RawReaction, raised, spans, text};
use super::decisions::{Modifier, Op, Step, Value};
use super::status::SampleEntry;
use crate::handles::PlayerHandle;
use crate::world::orewyn::plugin::types as t;
use crate::world::orewyn::status::ping as p;

fn value_in(v: t::Value) -> Value {
    match v {
        t::Value::Text(s) => Value::Text(text(s)),
        t::Value::Str(s) => Value::Str(s),
        t::Value::Int(i) => Value::Int(i),
        t::Value::Bytes(b) => Value::Bytes(b),
        t::Value::Entry(e) => Value::Entry(SampleEntry {
            name: e.name,
            uuid: e.uuid,
        }),
        t::Value::Player(h) => Value::Player(PlayerHandle::from_wit(h)),
        t::Value::Flag => Value::Flag,
        t::Value::Strings(s) => Value::Strings(s),
    }
}

pub(crate) fn raw_reaction(r: t::Reaction) -> RawReaction {
    RawReaction {
        event: raised(&r.event, r.body),
        id: r.id,
        world: r.world_name,
        fields: r
            .fields
            .into_iter()
            .map(|f| (f.field, f.values.into_iter().map(value_in).collect()))
            .collect(),
    }
}

fn value_out(v: Value) -> t::Value {
    match v {
        Value::Text(s) => t::Value::Text(spans(s)),
        Value::Str(s) => t::Value::Str(s),
        Value::Int(i) => t::Value::Int(i),
        Value::Bytes(b) => t::Value::Bytes(b),
        Value::Entry(e) => t::Value::Entry(p::SampleEntry {
            name: e.name,
            uuid: e.uuid,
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
