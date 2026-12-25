//! Neutral text as the network carries it.

use crate::model::TEAM_COLORS;
use crate::model::{Click, Content, Extra, Hover, Span, Style, Text};
use crate::protocol::{Nbt, NbtCompound, NbtList, TextComponent};

use super::setup;
use crate::edge::error::EdgeError;
use crate::edge::states::message_clicks::{CLICK_ID, CLICK_TOKEN};

/// A neutral text as a network text component: one span is a compound,
/// more are the `extra` list of an empty compound.
pub(crate) fn component(text: &Text) -> Result<TextComponent, EdgeError> {
    TextComponent::from_nbt(node(text)?).map_err(|e| setup(&e))
}

fn string(value: impl Into<String>) -> Nbt {
    Nbt::String(value.into())
}

pub(crate) fn node(text: &Text) -> Result<Nbt, EdgeError> {
    Ok(match text.spans.as_slice() {
        // The client refuses an empty `extra` list.
        [] => Nbt::Compound(NbtCompound::default().with("text", string(""))),
        [one] => span(one)?,
        spans => {
            let spans = spans.iter().map(span).collect::<Result<_, _>>()?;
            let empty = NbtCompound::default().with("text", string(""));
            Nbt::Compound(empty.with("extra", list(spans)?))
        }
    })
}

fn list(items: Vec<Nbt>) -> Result<Nbt, EdgeError> {
    NbtList::new(items).map(Nbt::List).map_err(|e| setup(&e))
}

fn span(s: &Span) -> Result<Nbt, EdgeError> {
    let extra = s.extra.as_deref();
    let mut c = match extra.map(|e| &e.content) {
        Some(Content::Translate(args)) => {
            let mut c = NbtCompound::default().with("translate", string(&s.text));
            if !args.is_empty() {
                let args = args.iter().map(node).collect::<Result<_, _>>()?;
                c.insert("with", list(args)?);
            }
            c
        }
        Some(Content::Keybind) => NbtCompound::default().with("keybind", string(&s.text)),
        Some(Content::Literal) | None => NbtCompound::default().with("text", string(&s.text)),
    };
    // The client leaves on a colour it does not know.
    if let Some(color) = s.color.as_deref().filter(|c| known(c)) {
        c.insert("color", string(color));
    }
    for (name, bit) in [
        ("bold", Style::BOLD),
        ("italic", Style::ITALIC),
        ("underlined", Style::UNDERLINED),
        ("strikethrough", Style::STRIKETHROUGH),
        ("obfuscated", Style::OBFUSCATED),
    ] {
        if s.style.has(bit) {
            c.insert(name, Nbt::Byte(1));
        }
    }
    if let Some(extra) = extra {
        parts(&mut c, extra)?;
    }
    Ok(Nbt::Compound(c))
}

fn action(action: &str, fields: NbtCompound) -> Nbt {
    Nbt::Compound(fields.with("action", string(action)))
}

fn click_event(click: &Click) -> Option<Nbt> {
    let (name, key, value) = match click {
        Click::Run(v) => ("run_command", "command", v),
        Click::Suggest(v) => ("suggest_command", "command", v),
        Click::Url(v) => ("open_url", "url", v),
        Click::Copy(v) => ("copy_to_clipboard", "value", v),
        // Only a message that the edge offered it in has a click.
        Click::Plugin(p) if p.token == 0 => return None,
        Click::Plugin(p) => {
            let payload = NbtCompound::default().with(CLICK_TOKEN, Nbt::Long(p.token));
            let fields = NbtCompound::default()
                .with("id", string(CLICK_ID))
                .with("payload", Nbt::Compound(payload));
            return Some(action("custom", fields));
        }
    };
    let fields = NbtCompound::default().with(key, string(value));
    Some(action(name, fields))
}

/// The click, the hover, the insertion, the font and the shadow colour.
fn parts(c: &mut NbtCompound, extra: &Extra) -> Result<(), EdgeError> {
    let one = |key: &str, value: Nbt| NbtCompound::default().with(key, value);
    if let Some(event) = extra.click.as_ref().and_then(click_event) {
        c.insert("click_event", event);
    }
    if let Some(hover) = &extra.hover {
        let event = match hover {
            Hover::Text(text) => action("show_text", one("value", node(text)?)),
            Hover::Item { id, count } => {
                let item = one("id", string(id)).with("count", Nbt::Int(i32::from(*count)));
                action("show_item", item)
            }
        };
        c.insert("hover_event", event);
    }
    if let Some(insertion) = &extra.insertion {
        c.insert("insertion", string(insertion));
    }
    if let Some(font) = &extra.font {
        c.insert("font", string(font));
    }
    if let Some(shadow) = extra.shadow {
        c.insert("shadow_color", Nbt::Int(shadow.cast_signed()));
    }
    Ok(())
}

/// A message of the management protocol: its translation key, else its text.
pub(crate) fn translatable(message: &crate::model::Message) -> Result<TextComponent, EdgeError> {
    let Some(key) = &message.translatable else {
        let literal = message.literal.clone().unwrap_or_default();
        return component(&Text::plain(literal));
    };
    let mut nbt = NbtCompound::default().with("translate", Nbt::String(key.clone()));
    if !message.translatable_params.is_empty() {
        let params = message.translatable_params.iter().cloned();
        let with = NbtList::new(params.map(Nbt::String).collect()).map_err(|e| setup(&e))?;
        nbt.insert("with", Nbt::List(with));
    }
    TextComponent::from_nbt(Nbt::Compound(nbt)).map_err(|e| setup(&e))
}

/// Whether the client reads this colour: a chat colour name or `#rrggbb`.
fn known(color: &str) -> bool {
    let hex = |h: &str| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit());
    TEAM_COLORS.contains(&color) || color.strip_prefix('#').is_some_and(hex)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_client_cannot_read_is_not_sent() {
        let sent = |spans| format!("{:?}", component(&Text { spans }));
        assert!(!sent(Vec::new()).contains("extra"));
        let colored = |color: &str| {
            sent(vec![Span {
                color: Some(color.to_owned()),
                ..Span::default()
            }])
        };
        assert!(!colored("orange").contains("orange"));
        assert!(colored("gold").contains("gold"));
        assert!(colored("#ffaa00").contains("#ffaa00"));
    }
}
