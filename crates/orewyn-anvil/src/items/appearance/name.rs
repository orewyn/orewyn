//! A stored text component as a name. Colours and styles are read; what a span does on
//! a click or hover and the arguments of a translation are not.

use crate::model::{Span, Style, Text};
use crate::wire::{Nbt, NbtCompound};

const STYLES: [(&str, u8); 5] = [
    ("bold", Style::BOLD),
    ("italic", Style::ITALIC),
    ("underlined", Style::UNDERLINED),
    ("strikethrough", Style::STRIKETHROUGH),
    ("obfuscated", Style::OBFUSCATED),
];

/// The text of a component: a string, a compound or a list of them.
pub(in crate::items) fn text(nbt: &Nbt) -> Option<Text> {
    let mut spans = Vec::new();
    add(nbt, &Span::default(), &mut spans);
    (!spans.is_empty()).then_some(Text { spans })
}

/// Adds the spans of `nbt`, which takes the colour and style of `parent` unless it has
/// its own. The reader of the NBT bounds how deep this goes.
fn add(nbt: &Nbt, parent: &Span, out: &mut Vec<Span>) {
    let mut span = Span {
        text: String::new(),
        ..parent.clone()
    };
    match nbt {
        Nbt::String(text) => {
            span.text.clone_from(text);
            out.push(span);
        }
        Nbt::List(list) => {
            for part in list.items() {
                add(part, &span, out);
            }
        }
        Nbt::Compound(c) => {
            // Vanilla wraps the parts of a list that mixes strings and compounds as `{"": part}`.
            if let Some(part) = c.get("") {
                return add(part, parent, out);
            }
            style(c, &mut span);
            own_text(c, &span, out);
            if let Some(Nbt::List(parts)) = c.get("extra") {
                for part in parts.items() {
                    add(part, &span, out);
                }
            }
        }
        _ => {}
    }
}

/// Puts the colour and the styles that `c` states on `span`.
fn style(c: &NbtCompound, span: &mut Span) {
    if let Some(color) = c.get("color").and_then(Nbt::as_str) {
        span.color = Some(color.to_owned());
    }
    for (key, flag) in STYLES {
        match c.get(key) {
            Some(Nbt::Byte(0)) => span.style.0 &= !flag,
            Some(Nbt::Byte(_)) => span.style.0 |= flag,
            _ => {}
        }
    }
}

/// Adds the translation or the text of `c` itself, in the colour and style of `span`.
fn own_text(c: &NbtCompound, span: &Span, out: &mut Vec<Span>) {
    if let Some(key) = c.get("translate").and_then(Nbt::as_str) {
        let mut translated = Text::translated(key).spans;
        for t in &mut translated {
            t.color.clone_from(&span.color);
            t.style = span.style;
        }
        out.append(&mut translated);
    } else if let Some(text) = c.get("text").and_then(Nbt::as_str) {
        out.push(Span {
            text: text.to_owned(),
            ..span.clone()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{Nbt, NbtCompound, text};
    use crate::wire::NbtList;

    #[test]
    fn a_part_that_vanilla_wrapped_in_a_mixed_list_is_read() {
        let string = |v: &str| Nbt::String(v.to_owned());
        let wrapped = NbtCompound::new().with("", string("b"));
        let styled = NbtCompound::new()
            .with("text", string("c"))
            .with("color", string("red"));
        let parts = vec![Nbt::Compound(wrapped), Nbt::Compound(styled)];
        let name = NbtCompound::new()
            .with("text", string("a"))
            .with("extra", Nbt::List(NbtList::new(parts).unwrap_or_default()));
        let read = text(&Nbt::Compound(name)).map(|t| t.to_plain());
        assert_eq!(read.as_deref(), Some("abc"));
    }
}
