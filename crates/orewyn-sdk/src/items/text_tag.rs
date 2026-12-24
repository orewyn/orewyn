//! Text as vanilla stores it in a component.

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::world::tag::{Compound, Tag};

use crate::text::{Span, Text, style};

const STYLES: [(&str, u8); 5] = [
    ("bold", style::BOLD),
    ("italic", style::ITALIC),
    ("underlined", style::UNDERLINED),
    ("strikethrough", style::STRIKETHROUGH),
    ("obfuscated", style::OBFUSCATED),
];

fn span(span: Span) -> Compound {
    let mut out = Compound::from([("text".into(), Tag::String(span.text))]);
    if let Some(color) = span.color {
        out.insert("color".into(), Tag::String(color));
    }
    for (name, bit) in STYLES {
        if span.style & bit != 0 {
            out.insert(name.into(), Tag::Byte(1));
        }
    }
    out
}

/// One span is a compound of its own; more go in `extra` of an empty one.
pub(super) fn write(text: Text) -> Tag {
    let mut spans = text.0;
    if spans.len() == 1
        && let Some(one) = spans.pop()
    {
        return Tag::Compound(span(one));
    }
    let extra: Vec<Tag> = spans.into_iter().map(|s| Tag::Compound(span(s))).collect();
    let mut out = Compound::from([("text".into(), Tag::String(String::new()))]);
    if !extra.is_empty() {
        out.insert("extra".into(), Tag::List(extra));
    }
    Tag::Compound(out)
}

/// The words of a stored text, without colour and style. A translated text gives its key.
pub(super) fn words(tag: &Tag) -> String {
    match tag {
        Tag::String(s) => s.clone(),
        Tag::List(parts) => parts.iter().map(words).collect(),
        Tag::Compound(c) => {
            let mut out = c
                .get("text")
                .or_else(|| c.get("translate"))
                .map(words)
                .unwrap_or_default();
            if let Some(extra) = c.get("extra") {
                out.push_str(&words(extra));
            }
            out
        }
        _ => String::new(),
    }
}
