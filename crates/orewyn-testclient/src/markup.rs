//! A text component as test markup: each span's text, with `[colour]`
//! before a span that has a colour and `*` around a bold one. A plain
//! component is its text. A span that a click or a hover acts on has
//! `<suggest_command /the command>` or `<show_text translation.key>` before its text,
//! and so does its insertion, font and shadow colour (`<shadow #aarrggbb>`).
//! A translated span is its key, with any parameters in parentheses, and a key
//! binding is `{key.jump}`.

use std::fmt::Write as _;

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
            if let Some(key) = c.get("keybind").and_then(Nbt::as_str) {
                let _ = write!(out, "{{{key}}}");
            }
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

/// The click and hover events of a span, and its insertion, font and shadow colour.
fn events(c: &NbtCompound, out: &mut String) {
    for event in ["click_event", "hover_event"] {
        let Some(Nbt::Compound(e)) = c.get(event) else {
            continue;
        };
        let action = e.get("action").and_then(Nbt::as_str).unwrap_or_default();
        let mut value = String::new();
        if let Some(Nbt::Int(count)) = e.get("count") {
            let _ = write!(value, "{count} ");
        }
        for key in ["command", "url", "value", "id"] {
            if let Some(v) = e.get(key) {
                node(v, &mut value);
            }
        }
        let _ = write!(out, "<{action} {value}>");
    }
    for key in ["insertion", "font"] {
        if let Some(v) = c.get(key).and_then(Nbt::as_str) {
            let _ = write!(out, "<{key} {v}>");
        }
    }
    if let Some(Nbt::Int(argb)) = c.get("shadow_color") {
        let _ = write!(out, "<shadow #{:08x}>", argb.cast_unsigned());
    }
}
