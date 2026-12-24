//! A text component as test markup: each span's text, with `[colour]`
//! before a span that has a colour and `*` around a bold one. A plain
//! component is its text. A span that a click or a hover acts on has
//! `<suggest_command /the command>` or `<show_text translation.key>` before its text.
//! A translated span is its key, with any parameters in parentheses.

use crate::protocol::{Nbt, NbtCompound, TextComponent};

/// The markup of a component.
#[must_use]
pub fn markup(text: &TextComponent) -> String {
    let mut out = String::new();
    node(text.as_nbt(), &mut out);
    out
}

fn node(nbt: &Nbt, out: &mut String) {
    match nbt {
        Nbt::String(s) => out.push_str(s),
        Nbt::List(list) => list.items().iter().for_each(|n| node(n, out)),
        Nbt::Compound(c) => {
            let text = c.get("text").and_then(Nbt::as_str).unwrap_or_default();
            let bold = matches!(c.get("bold"), Some(Nbt::Byte(1)));
            if let Some(color) = c.get("color").and_then(Nbt::as_str) {
                out.push('[');
                out.push_str(color);
                out.push(']');
            }
            events(c, out);
            let mark = if bold { "*" } else { "" };
            out.push_str(mark);
            out.push_str(text);
            out.push_str(mark);
            translated(c, out);
            if let Some(Nbt::List(extra)) = c.get("extra") {
                extra.items().iter().for_each(|n| node(n, out));
            }
        }
        _ => {}
    }
}

/// The key that the client translates, with its parameters in parentheses.
fn translated(c: &NbtCompound, out: &mut String) {
    let Some(key) = c.get("translate").and_then(Nbt::as_str) else {
        return;
    };
    out.push_str(key);
    if let Some(Nbt::List(with)) = c.get("with") {
        out.push('(');
        for (index, param) in with.items().iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            node(param, out);
        }
        out.push(')');
    }
}

/// The click and hover events of a span.
fn events(c: &NbtCompound, out: &mut String) {
    for (event, value) in [("click_event", "command"), ("hover_event", "value")] {
        let Some(Nbt::Compound(e)) = c.get(event) else {
            continue;
        };
        let action = e.get("action").and_then(Nbt::as_str).unwrap_or_default();
        let value = match e.get(value) {
            Some(Nbt::Compound(shown)) => shown.get("translate").and_then(Nbt::as_str),
            other => other.and_then(Nbt::as_str),
        };
        out.push('<');
        out.push_str(action);
        out.push(' ');
        out.push_str(value.unwrap_or_default());
        out.push('>');
    }
}
