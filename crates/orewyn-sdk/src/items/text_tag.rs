//! Text as vanilla stores it in a component.

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::world::tag::{Compound, Tag};

use crate::text::{Click, Content, Extra, Hover, Span, Text, style};

const STYLES: [(&str, u8); 5] = [
    ("bold", style::BOLD),
    ("italic", style::ITALIC),
    ("underlined", style::UNDERLINED),
    ("strikethrough", style::STRIKETHROUGH),
    ("obfuscated", style::OBFUSCATED),
];

fn span(span: Span) -> Compound {
    let extra = span.extra.map(|e| *e).unwrap_or_default();
    let content = match extra.content {
        Content::Literal => "text",
        Content::Translate(_) => "translate",
        Content::Keybind => "keybind",
    };
    let mut out = Compound::from([(content.into(), Tag::String(span.text))]);
    if let Some(color) = span.color {
        out.insert("color".into(), Tag::String(color));
    }
    for (name, bit) in STYLES {
        if span.style & bit != 0 {
            out.insert(name.into(), Tag::Byte(1));
        }
    }
    parts(&mut out, extra);
    out
}

fn compound<const N: usize>(entries: [(&str, Tag); N]) -> Tag {
    Tag::Compound(entries.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

/// The arguments of a translation, the click, the hover, the insertion, the font and
/// the shadow colour.
fn parts(out: &mut Compound, extra: Extra) {
    if let Content::Translate(with) = extra.content
        && !with.is_empty()
    {
        out.insert(
            "with".into(),
            Tag::List(with.into_iter().map(write).collect()),
        );
    }
    let click = extra.click.and_then(|click| match click {
        Click::Run(v) => Some(("run_command", "command", v)),
        Click::Suggest(v) => Some(("suggest_command", "command", v)),
        Click::Url(v) => Some(("open_url", "url", v)),
        Click::Copy(v) => Some(("copy_to_clipboard", "value", v)),
        // Only a sent message can offer it: a stored text loses it.
        Click::Plugin { .. } => None,
    });
    if let Some((action, key, value)) = click {
        let fields = [
            ("action", Tag::String(action.into())),
            (key, Tag::String(value)),
        ];
        out.insert("click_event".into(), compound(fields));
    }
    if let Some(hover) = extra.hover {
        let event = match hover {
            Hover::Text(text) => compound([
                ("action", Tag::String("show_text".into())),
                ("value", write(text)),
            ]),
            Hover::Item { id, count } => compound([
                ("action", Tag::String("show_item".into())),
                ("id", Tag::String(id)),
                ("count", Tag::Int(i32::from(count))),
            ]),
        };
        out.insert("hover_event".into(), event);
    }
    if let Some(insertion) = extra.insertion {
        out.insert("insertion".into(), Tag::String(insertion));
    }
    if let Some(font) = extra.font {
        out.insert("font".into(), Tag::String(font));
    }
    if let Some(shadow) = extra.shadow {
        out.insert("shadow_color".into(), Tag::Int(shadow.cast_signed()));
    }
}

/// One span is a compound of its own. More spans go in `extra` of an empty one.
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
                .or_else(|| c.get("keybind"))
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
