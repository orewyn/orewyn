//! A decision as one line of text, for the inspector.

use crate::kernel::events::wire::{Datum, Modifier, Op, Step};

fn datum(d: &Datum) -> String {
    match d {
        Datum::Text(t) => format!("{:?}", t.to_plain()),
        Datum::Str(s) => format!("{s:?}"),
        Datum::Int(i) => i.to_string(),
        Datum::Bytes(b) => format!("{} bytes", b.len()),
        Datum::Entry(e) => format!("{:?}", e.name),
        Datum::Player(h) => format!("player {}:{}", h.slot, h.generation),
        Datum::Flag => "flag".to_owned(),
        Datum::Strings(s) => format!("{} strings", s.len()),
    }
}

/// The payload of a decision as text.
#[must_use]
pub fn describe(op: &Op) -> String {
    match op {
        Op::Allow | Op::Cancel => String::new(),
        Op::Override(v) | Op::Set(v) | Op::Add(v) | Op::Remove(v) => datum(v),
        Op::Modify(Modifier::Plus(x)) => format!("+{x}"),
        Op::Modify(Modifier::Times(x)) => format!("*{x}"),
        Op::Modify(Modifier::Clamp(a, b)) => format!("clamp {a}..{b}"),
        Op::Transform(Step::Prefix(t)) => format!("prefix {:?}", t.to_plain()),
        Op::Transform(Step::Suffix(t)) => format!("suffix {:?}", t.to_plain()),
        Op::Transform(Step::Color(c)) => format!("color {c}"),
        Op::Transform(Step::Replace(t)) => format!("replace {:?}", t.to_plain()),
    }
}
