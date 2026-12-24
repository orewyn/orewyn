//! Neutral text as the network carries it.

use crate::edge::states::board::TEAM_COLORS;
use crate::model::Text;
use crate::protocol::{Nbt, NbtCompound, NbtList, TextComponent};

use super::setup;
use crate::edge::error::EdgeError;

/// A neutral text as a network text component: one span is a compound,
/// more are the `extra` list of an empty compound.
pub(crate) fn component(text: &Text) -> Result<TextComponent, EdgeError> {
    fn span(s: &crate::model::Span) -> Nbt {
        let mut c = NbtCompound::default().with("text", Nbt::String(s.text.clone()));
        // The client leaves on a colour it does not know.
        if let Some(color) = s.color.as_deref().filter(|c| known(c)) {
            c.insert("color", Nbt::String(color.to_owned()));
        }
        for (name, bit) in [
            ("bold", crate::model::Style::BOLD),
            ("italic", crate::model::Style::ITALIC),
            ("underlined", crate::model::Style::UNDERLINED),
            ("strikethrough", crate::model::Style::STRIKETHROUGH),
            ("obfuscated", crate::model::Style::OBFUSCATED),
        ] {
            if s.style.has(bit) {
                c.insert(name, Nbt::Byte(1));
            }
        }
        if let Some(s) = &s.suggests {
            let action = |action: &str, key: &str, value: Nbt| {
                let c = NbtCompound::default().with("action", Nbt::String(action.to_owned()));
                Nbt::Compound(c.with(key, value))
            };
            let command = Nbt::String(s.command.clone());
            c.insert("click_event", action("suggest_command", "command", command));
            let hint = NbtCompound::default().with("translate", Nbt::String(s.hint.clone()));
            c.insert(
                "hover_event",
                action("show_text", "value", Nbt::Compound(hint)),
            );
        }
        Nbt::Compound(c)
    }
    let nbt = match text.spans.as_slice() {
        // The client refuses an empty `extra` list.
        [] => Nbt::Compound(NbtCompound::default().with("text", Nbt::String(String::new()))),
        [one] => span(one),
        spans => {
            let list = NbtList::new(spans.iter().map(span).collect()).map_err(|e| setup(&e))?;
            Nbt::Compound(
                NbtCompound::default()
                    .with("text", Nbt::String(String::new()))
                    .with("extra", Nbt::List(list)),
            )
        }
    };
    TextComponent::from_nbt(nbt).map_err(|e| setup(&e))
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
    use crate::model::Span;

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
