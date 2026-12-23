//! A text component as test markup: each span's text, with `[colour]`
//! before a span that has a colour and `*` around a bold one. A plain
//! component is its text.

use orewyn_protocol::{Nbt, TextComponent};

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
            let mark = if bold { "*" } else { "" };
            out.push_str(mark);
            out.push_str(text);
            out.push_str(mark);
            if let Some(Nbt::List(extra)) = c.get("extra") {
                extra.items().iter().for_each(|n| node(n, out));
            }
        }
        _ => {}
    }
}
